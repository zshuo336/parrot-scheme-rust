use crate::{Cancellation, DatumReader, ErrorKind, Limits, ResourceLimits};
use core::{num::NonZeroUsize, task::Poll};

#[test]
fn decimal_conversion_can_be_cancelled_after_scan_and_vm_reused() {
    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 42)").unwrap();
    for text in [
        "123456789".repeat(256),
        alloc::string::String::from("#d#e+") + &"9".repeat(2304),
        alloc::string::String::from("#b") + &"1010".repeat(576),
        alloc::string::String::from("#E#o-") + &"507".repeat(768),
        alloc::string::String::from("#X#i") + &"ff01".repeat(576),
        alloc::format!("{}/3", "9".repeat(2304)),
        alloc::format!("#x-1/{}", "af01".repeat(576)),
        alloc::format!("{}-2i", "9".repeat(2304)),
        alloc::format!("#o1+{}i", "507".repeat(768)),
        alloc::format!("+{}i", "9".repeat(2304)),
        alloc::format!("#e{}e-5", "9".repeat(2304)),
        alloc::format!("#d#E+0.{}125", "0".repeat(2304)),
        alloc::format!("#e{}1.200F+3333", "0".repeat(2304)),
    ] {
        let token = Cancellation::default();
        vm.set_cancellation(token.clone()).unwrap();
        let mut submission = vm.prepare_named("decimal.ss", &text).unwrap();
        // The scanner has consumed the token; conversion still has work to yield.
        for _ in 0..15 {
            assert!(
                submission
                    .read_slice(NonZeroUsize::MIN)
                    .unwrap()
                    .is_pending()
            );
        }
        token.cancel();
        assert_eq!(
            submission.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        while submission.discard_slice(NonZeroUsize::MIN).is_pending() {}
        drop(submission);
        vm.set_cancellation(Cancellation::default()).unwrap();
        assert_eq!(vm.eval("retained").unwrap().values, ["42"]);
    }
}

#[test]
fn discard_slice_retains_malformed_container_until_host_reclaims_it() {
    let mut vm = crate::Vm::default();
    let source = alloc::format!("(1 2 {}]", "name ".repeat(512));
    let mut sub = vm.prepare_named("bad-close.ss", &source).unwrap();
    let error = sub.read_slice(NonZeroUsize::MAX).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Reader);
    assert_eq!(error.span.unwrap().start_byte, source.len() - 1);
    let mut calls = 0;
    while sub
        .discard_slice(NonZeroUsize::new(16).unwrap())
        .is_pending()
    {
        calls += 1;
        assert!(calls < 300);
    }
    assert!(calls >= 512 / 16);
    drop(sub);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn discard_slice_releases_every_read_stage_and_keeps_bindings() {
    let source = alloc::format!(
        "(set! retained 0) '(#(#vu8(1 2) {} last) . (x . #(1 2))) 42",
        "(a . #(1 2)) ".repeat(40)
    );
    for read_steps in [0, 1, 24, 63, 240, 521, 1024, usize::MAX] {
        let mut vm = crate::Vm::default();
        vm.enable_interaction().unwrap();
        vm.eval("(define retained 42)").unwrap();
        let mut sub = vm.prepare_named("discard.ss", &source).unwrap();
        if let Some(width) = NonZeroUsize::new(read_steps) {
            let _ = sub.read_slice(width).unwrap();
        }
        let first = sub.discard_slice(NonZeroUsize::MIN);
        if read_steps >= 24 {
            assert!(first.is_pending());
        }
        assert_eq!(
            sub.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
            ErrorKind::State
        );
        let mut calls = 0;
        while sub
            .discard_slice(NonZeroUsize::new(7).unwrap())
            .is_pending()
        {
            calls += 1;
            assert!(calls < 4096);
        }
        assert!(sub.discard_slice(NonZeroUsize::MIN).is_ready());
        assert_eq!(sub.start().unwrap_err().kind, ErrorKind::State);
        assert_eq!(vm.eval("retained").unwrap().values, ["42"]);
    }
}

#[test]
fn discard_slice_after_cancellation_reclaims_partially_copied_children() {
    let mut vm = crate::Vm::default();
    let token = Cancellation::default();
    vm.set_cancellation(token.clone()).unwrap();
    let source = alloc::format!("'(({}))", "123 ".repeat(1500));
    let mut sub = vm.prepare_named("discard.ss", &source).unwrap();
    assert!(
        sub.read_slice(NonZeroUsize::new(2000).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    let err = sub.read_slice(NonZeroUsize::MIN).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Cancelled);
    assert_eq!(err.span.unwrap().name, "discard.ss");
    let mut pending = 0;
    while sub
        .discard_slice(NonZeroUsize::new(8).unwrap())
        .is_pending()
    {
        pending += 1;
        assert!(pending < 3000);
    }
    assert!(pending > 1500 / 8);
    drop(sub);
    vm.set_cancellation(Cancellation::default()).unwrap();
    assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
}

#[test]
fn location_cursor_rejoins_nested_vectors_and_dotted_tails_with_equal_usage() {
    let source = alloc::format!(
        "'(#((x . #(1 2)) ({0} . #vu8(3 4))) . (#({0}) . last)) 42",
        "abc ".repeat(80)
    );
    let make = || {
        DatumReader::with_resources(
            "shape.ss",
            &source,
            Limits::default(),
            Cancellation::default(),
        )
        .unwrap()
    };
    let mut sync = make();
    let expected = sync.read_all().unwrap();
    assert_eq!(expected.len(), 2);
    assert_eq!(expected[1].value.write(), "42");
    let expected_usage = sync.budget.unwrap().usage();
    for width in [1, 7, 64, 257] {
        let mut reader = make();
        let mut done = 0;
        let mut yields = 0;
        loop {
            match reader
                .read_slice(NonZeroUsize::new(width).unwrap())
                .unwrap()
            {
                Poll::Ready(Some(node)) => {
                    assert_eq!(node, expected[done]);
                    done += 1;
                }
                Poll::Ready(None) => break,
                Poll::Pending => yields += 1,
            }
        }
        assert!(yields > 0);
        assert_eq!(done, expected.len());
        assert_eq!(reader.budget.unwrap().usage(), expected_usage);
    }
}

#[test]
fn location_cursor_charges_each_child_once_and_can_finish_synchronously() {
    let n = 1024;
    let source = alloc::format!("(({}))", "123 ".repeat(n));
    let make = || {
        DatumReader::with_resources(
            "wide.ss",
            &source,
            Limits::default(),
            Cancellation::default(),
        )
        .unwrap()
    };
    let mut sync = make();
    let expected = sync.read_next().unwrap();
    let expected_usage = sync.budget.unwrap().usage();
    let mut reader = make();
    // 两个左括号、n 个数和内括号正好耗尽本片，待复制的树已完整读入。
    assert!(
        reader
            .read_slice(NonZeroUsize::new(n + 3).unwrap())
            .unwrap()
            .is_pending()
    );
    let before = reader.budget.as_ref().unwrap().usage();
    assert!(
        reader
            .read_slice(NonZeroUsize::new(64).unwrap())
            .unwrap()
            .is_pending()
    );
    let after = reader.budget.as_ref().unwrap().usage();
    assert!(after.work_units > before.work_units && after.work_units < expected_usage.work_units);
    assert_eq!(reader.read_next().unwrap(), expected);
    assert_eq!(reader.budget.unwrap().usage(), expected_usage);
}

#[test]
fn location_cursor_cancel_during_wide_copy_does_not_publish_earlier_forms() {
    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define x 41)").unwrap();
    let token = Cancellation::default();
    vm.set_cancellation(token.clone()).unwrap();
    let source = alloc::format!("(set! x 0) '(({}))", "123 ".repeat(1024));
    let mut sub = vm.prepare_named("pending.ss", &source).unwrap();
    // 已越过 1,024 个数字和内层右括号，当前让出发生在位置值的复制中。
    assert!(
        sub.read_slice(NonZeroUsize::new(1100).unwrap())
            .unwrap()
            .is_pending()
    );
    assert!(
        sub.read_slice(NonZeroUsize::new(64).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    let error = sub.start().unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert_eq!(error.span.unwrap().name, "pending.ss");
    vm.set_cancellation(Cancellation::default()).unwrap();
    assert_eq!(vm.eval("(+ x 1)").unwrap().values, ["42"]);
}

#[test]
fn nested_location_copies_charge_the_retained_value_before_allocating_it() {
    let width = 2048;
    let flat = alloc::format!("({})", "#t ".repeat(width));
    let mut reader =
        DatumReader::with_resources("x", &flat, Limits::default(), Cancellation::default())
            .unwrap();
    reader.read_next().unwrap().unwrap();
    let flat_bytes = reader.budget.as_ref().unwrap().usage().allocation_bytes;
    let nested = alloc::format!("({flat})");
    let minimum = width as u64 * core::mem::size_of::<crate::Datum>() as u64;
    let mut reader =
        DatumReader::with_resources("x", &nested, Limits::default(), Cancellation::default())
            .unwrap();
    reader.read_next().unwrap().unwrap();
    assert!(reader.budget.as_ref().unwrap().usage().allocation_bytes >= flat_bytes + minimum);
    let mut limits = Limits::default();
    limits.resources.allocation_bytes = flat_bytes + minimum / 2;
    limits.resources.source_bytes = 1 << 16;
    limits.resources.snapshot_bytes = 0;
    let mut reader =
        DatumReader::with_resources("x", &nested, limits, Cancellation::default()).unwrap();
    let error = reader.read_all().unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Allocation"));
}

#[test]
fn sliced_abbreviation_assembly_preserves_dotted_locations_and_can_cancel_after_consumption() {
    let text = alloc::format!("{}(#({}) . tail)", "'".repeat(12), "#t ".repeat(257));
    let reference = DatumReader::new("nested.ss", &text, Limits::default())
        .unwrap()
        .read_next()
        .unwrap()
        .unwrap();
    let mut reader = DatumReader::new("nested.ss", &text, Limits::default()).unwrap();
    assert!(
        reader
            .read_slice(NonZeroUsize::new(285).unwrap())
            .unwrap()
            .is_pending()
    );
    let complete = reader.read_next().unwrap().unwrap();
    assert_eq!(complete, reference);
    let mut node = &complete;
    for _ in 0..12 {
        assert_eq!(node.children[0].span.text().unwrap().unwrap(), "'");
        node = &node.children[1];
    }
    assert_eq!(node.children[0].children.len(), 257);
    assert_eq!(node.children[1].span.text().unwrap().unwrap(), "tail");

    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 41)").unwrap();
    let token = Cancellation::default();
    vm.set_cancellation(token.clone()).unwrap();
    let program = alloc::format!("(set! retained 0) {text}");
    let mut submission = vm.prepare_named("nested.ss", &program).unwrap();
    assert!(
        submission
            .read_slice(NonZeroUsize::new(300).unwrap())
            .unwrap()
            .is_pending()
    );
    assert!(
        submission
            .read_slice(NonZeroUsize::new(64).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    assert_eq!(submission.start().unwrap_err().kind, ErrorKind::Cancelled);
    vm.set_cancellation(Cancellation::default()).unwrap();
    assert_eq!(vm.eval("(+ retained 1)").unwrap().values, ["42"]);
}

#[test]
fn exhausted_location_copy_leaves_the_interaction_binding_intact() {
    let mut limits = Limits::default();
    limits.resources.allocation_bytes = 8 << 20;
    limits.resources.snapshot_bytes = 0;
    limits.resources.source_bytes = 1 << 20;
    let mut vm = crate::Vm::new(limits).unwrap();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 41)").unwrap();
    let text = alloc::format!(
        "(set! retained 0) {}({})",
        "'".repeat(48),
        "#t ".repeat(4096)
    );
    let mut submission = vm.prepare_named("limited.ss", &text).unwrap();
    let error = loop {
        match submission.read_slice(NonZeroUsize::new(64).unwrap()) {
            Ok(Poll::Pending) => {}
            Ok(Poll::Ready(())) => panic!("expected a Reader allocation limit"),
            Err(e) => break e,
        }
    };
    assert_eq!(error.kind, ErrorKind::Resource);
    assert_eq!(error.span.unwrap().name, "limited.ss");
    drop(submission);
    assert_eq!(vm.eval("(+ retained 1)").unwrap().values, ["42"]);
}

#[test]
fn sliced_reader_keeps_locations_comments_and_resource_usage_across_yields() {
    let source = "#!r6rs #;#;1 [x y] '(α #; discarded (b . c) #vu8(1 2)) 42 #;()";
    let make = || {
        DatumReader::with_resources(
            "step.ss",
            source,
            Limits::default(),
            Cancellation::default(),
        )
        .unwrap()
    };
    let mut synchronous = make();
    let reference = synchronous.read_all().unwrap();
    assert_eq!(reference.len(), 2);
    assert_eq!(
        reference[0].span.text().unwrap().unwrap(),
        "'(α #; discarded (b . c) #vu8(1 2))"
    );
    assert_eq!(reference[1].value.write(), "42");
    for width in [1, 2, 3, 5, 9] {
        let mut reader = make();
        let mut done = 0;
        let mut yields = 0;
        loop {
            match reader
                .read_slice(NonZeroUsize::new(width).unwrap())
                .unwrap()
            {
                Poll::Pending => yields += 1,
                Poll::Ready(Some(node)) => {
                    assert_eq!(node, reference[done]);
                    done += 1;
                }
                Poll::Ready(None) => break,
            }
        }
        assert!(yields > 0);
        assert_eq!(done, reference.len());
        assert_eq!(
            reader.budget.unwrap().usage(),
            synchronous.budget.as_ref().unwrap().usage()
        );
    }
}

#[test]
fn sliced_reader_handover_and_failure_preserve_the_consumed_offset() {
    for width in [1, 2, 4] {
        let steps = NonZeroUsize::new(width).unwrap();
        let mut reader =
            DatumReader::new("mix.ss", "#;(a b c d) '(x . y) 42", Limits::default()).unwrap();
        assert!(reader.read_slice(steps).unwrap().is_pending());
        assert_eq!(
            reader.read_next().unwrap().unwrap().value.write(),
            "(quote (x . y))"
        );
        assert_eq!(reader.read_next().unwrap().unwrap().value.write(), "42");
        assert!(reader.read_slice(steps).unwrap().is_ready());
    }
    for text in ["(a b c]", "#;(a b c]", "(#;)", "(x .", "(#vu8(256))", "']"] {
        let make = || DatumReader::new("bad.ss", text, Limits::default()).unwrap();
        let expected = make().read_next().unwrap_err();
        let mut sliced = make();
        let actual = loop {
            match sliced.read_slice(NonZeroUsize::MIN) {
                Ok(Poll::Pending) => continue,
                Err(e) => break e,
                Ok(Poll::Ready(_)) => panic!("unexpected success: {text}"),
            }
        };
        assert_eq!(
            (
                actual.kind,
                actual.incomplete,
                actual.message,
                actual.offset,
                actual.span
            ),
            (
                expected.kind,
                expected.incomplete,
                expected.message,
                expected.offset,
                expected.span
            )
        );
    }
}

#[test]
fn sliced_reader_observes_cancellation_and_node_limit_after_a_yield() {
    let token = Cancellation::default();
    let mut reader =
        DatumReader::with_cancellation("cancel.ss", "(1 2 3)", Limits::default(), token.clone())
            .unwrap();
    assert!(reader.read_slice(NonZeroUsize::MIN).unwrap().is_pending());
    token.cancel();
    assert_eq!(reader.read_next().unwrap_err().kind, ErrorKind::Cancelled);
    let limits = Limits {
        syntax_nodes: 2,
        ..Limits::default()
    };
    let mut reader = DatumReader::new("limit.ss", "(a b)", limits).unwrap();
    for _ in 0..2 {
        assert!(reader.read_slice(NonZeroUsize::MIN).unwrap().is_pending());
    }
    let err = reader.read_slice(NonZeroUsize::MIN).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Resource);
    assert_eq!(err.span.unwrap().start_byte, 3);
}

#[test]
fn bounded_tool_reader_accumulates_work_across_datums_and_recovers_in_a_new_reader() {
    let limits = Limits {
        resources: ResourceLimits {
            allocation_bytes: 1 << 20,
            source_bytes: 1 << 16,
            snapshot_bytes: 0,
            work_units: 500,
        },
        ..Default::default()
    };
    let mut reader = DatumReader::with_resources(
        "tool.ss",
        &"1 ".repeat(200),
        limits,
        Cancellation::default(),
    )
    .unwrap();
    let mut previous = reader.budget.as_ref().unwrap().usage().work_units;
    let mut completed = 0;
    loop {
        match reader.read_next() {
            Ok(Some(_)) => {
                completed += 1;
                let current = reader.budget.as_ref().unwrap().usage().work_units;
                assert!(current > previous);
                previous = current;
            }
            Err(error) => {
                assert_eq!(error.kind, ErrorKind::Resource);
                assert!(error.message.contains("Work"));
                break;
            }
            Ok(None) => panic!("the cumulative work budget must stop the input"),
        }
    }
    assert!(completed > 0 && completed < 200);
    assert!(reader.budget.as_ref().unwrap().usage().work_units <= 500);
    let mut next =
        DatumReader::with_resources("next.ss", "42", Limits::default(), Cancellation::default())
            .unwrap();
    assert_eq!(next.read_next().unwrap().unwrap().value.write(), "42");
}

#[test]
fn tool_reader_rejects_source_before_copy_and_cancellation_precedes_invalid_limits() {
    let mut limits = Limits::default();
    limits.resources.source_bytes = 1;
    assert!(
        matches!(DatumReader::with_resources("large.ss", "123", limits, Cancellation::default()), Err(error) if error.kind == ErrorKind::Resource)
    );
    let cancellation = Cancellation::default();
    cancellation.cancel();
    let mut limits = Limits::default();
    limits.resources.allocation_bytes = 0;
    assert!(
        matches!(DatumReader::with_resources("cancel.ss", "123", limits, cancellation), Err(error) if error.kind == ErrorKind::Cancelled)
    );
}

#[test]
fn short_exact_exponents_yield_while_building_the_magnitude() {
    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 42)").unwrap();
    for source in ["#e1e16000", "#D#E-25s-16000", "#e+.5L+16000"] {
        let token = Cancellation::default();
        vm.set_cancellation(token.clone()).unwrap();
        let mut input = vm.prepare_named("exp.ss", source).unwrap();
        assert!(
            input
                .read_slice(NonZeroUsize::new(20).unwrap())
                .unwrap()
                .is_pending(),
            "{source}"
        );
        token.cancel();
        assert_eq!(
            input.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        drop(input);
        vm.set_cancellation(Cancellation::default()).unwrap();
        assert_eq!(vm.eval("retained").unwrap().values, ["42"]);
    }
}

#[test]
fn long_mantissa_width_keeps_the_same_budget_and_cancels_between_digits() {
    let zeros = "0".repeat(8192);
    let source = alloc::format!("#e1.25|{zeros}53-2.5|{zeros}53i");
    let mut vm = crate::Vm::default();
    let form =
        alloc::format!("(and (= {source} 5/4-5/2i) (eqv? {source} (string->number \"{source}\")))");
    assert_eq!(vm.eval(&form).unwrap().values, ["#t"]);

    let mut whole = DatumReader::with_resources(
        "width.ss",
        &source,
        Limits::default(),
        Cancellation::default(),
    )
    .unwrap();
    let expected = whole.read_next().unwrap();
    let usage = whole.budget.unwrap().usage();
    let token = Cancellation::default();
    let mut sliced =
        DatumReader::with_resources("width.ss", &source, Limits::default(), token.clone()).unwrap();
    loop {
        if let Poll::Ready(value) = sliced.read_slice(NonZeroUsize::MIN).unwrap() {
            assert_eq!(value, expected);
            break;
        }
    }
    assert_eq!(sliced.budget.unwrap().usage(), usage);
    // A scalar token uses one lexical pass before validating the precision digits.
    let scalar = alloc::format!("#e1.25|{zeros}53");
    let mut interrupted =
        DatumReader::with_resources("width.ss", &scalar, Limits::default(), token.clone()).unwrap();
    assert!(
        interrupted
            .read_slice(NonZeroUsize::new(49).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    assert_eq!(
        interrupted.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
        ErrorKind::Cancelled
    );
}

#[test]
fn long_mantissa_width_agrees_across_sliced_and_string_readers() {
    let zeros = "0".repeat(1024);
    let mut vm = crate::Vm::default();
    for (digits, expected) in [
        ("0", "0"),
        ("2", "1"),
        ("53", "5/4"),
        ("18446744073709551615", "5/4"),
        ("18446744073709551616", "5/4"),
    ] {
        let token = alloc::format!("#e1.25|{zeros}{digits}");
        let form = alloc::format!("(list {token} (string->number \"{token}\"))");
        assert_eq!(
            vm.eval(&form).unwrap().values,
            [alloc::format!("({expected} {expected})")]
        );
    }
    let bad = alloc::format!("#e1.25|{zeros}x");
    assert_eq!(vm.eval(&bad).unwrap_err().kind, ErrorKind::Reader);
    assert_eq!(
        vm.eval(&alloc::format!("(string->number \"{bad}\")"))
            .unwrap()
            .values,
        ["#f"]
    );
}

#[test]
fn precision_suffix_yields_after_scanning_long_exact_decimal() {
    let source = alloc::format!("#e0.{}|53", "7".repeat(4096));
    let token = Cancellation::default();
    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 42)").unwrap();
    vm.set_cancellation(token.clone()).unwrap();
    let mut input = vm.prepare_named("width.ss", &source).unwrap();
    // The lexical scanner and decimal grammar each take 17 steps for this token.
    assert!(
        input
            .read_slice(NonZeroUsize::new(48).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    assert_eq!(
        input.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
        ErrorKind::Cancelled
    );
    drop(input);
    vm.set_cancellation(Cancellation::default()).unwrap();
    assert_eq!(vm.eval("retained").unwrap().values, ["42"]);
}

#[test]
fn wide_fraction_yields_during_reduction_after_both_hex_components() {
    // The two magnitudes differ by two. Binary GCD successively removes low bits.
    let n = "f".repeat(2048);
    let d = alloc::format!("{}d", "f".repeat(2047));
    let source = alloc::format!("#x-{n}/{d}");
    let token = Cancellation::default();
    let mut vm = crate::Vm::default();
    vm.enable_interaction().unwrap();
    vm.eval("(define retained 42)").unwrap();
    vm.set_cancellation(token.clone()).unwrap();
    let mut input = vm.prepare_named("gcd.ss", &source).unwrap();
    // The scanner and radix packer each consume 256 characters per step.
    assert!(
        input
            .read_slice(NonZeroUsize::new(80).unwrap())
            .unwrap()
            .is_pending()
    );
    token.cancel();
    assert_eq!(
        input.read_slice(NonZeroUsize::MIN).unwrap_err().kind,
        ErrorKind::Cancelled
    );
    drop(input);
    vm.set_cancellation(Cancellation::default()).unwrap();
    assert_eq!(vm.eval("retained").unwrap().values, ["42"]);
}
