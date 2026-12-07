use parrot_scheme_rust::{Cancellation, CompilationInspector, DatumReader, Limits, Vm};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
};

const PAYLOAD: usize = 50_297;
const BAD_LIBRARY: &str = "(library (rnrs custom) (export) (import (rnrs)))";
thread_local! { static COPIES: Cell<Option<(usize, usize, usize)>> = const { Cell::new(None) }; }
struct CountingAllocator;
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn record(size: usize) {
    COPIES.with(|n| {
        if let Some((low, high, count)) = n.get() {
            if (low..=high).contains(&size) {
                n.set(Some((low, high, count + 1)));
            }
        }
    });
}
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
fn measured<T>(run: impl FnOnce() -> T) -> (T, usize) {
    measured_size(PAYLOAD, run)
}
fn measured_size<T>(size: usize, run: impl FnOnce() -> T) -> (T, usize) {
    measured_range(size, size, run)
}
fn measured_range<T>(low: usize, high: usize, run: impl FnOnce() -> T) -> (T, usize) {
    COPIES.set(Some((low, high, 0)));
    let result = run();
    (result, COPIES.replace(None).unwrap().2)
}

fn check_scalar_write(make: &str, set: &str, get: &str, value: &str, expected: &str) {
    let observe = |write| {
        let mutation = if write {
            format!("({set} x 7 {value})")
        } else {
            "#f".into()
        };
        let src = format!(
            "(import (rnrs) (rnrs mutable-strings)) (let* ((x ({make} {PAYLOAD})) (alias x)) {mutation} ({get} alias 7))"
        );
        let mut vm = Vm::default();
        let (answer, count) = measured_range(PAYLOAD, usize::MAX, || vm.eval(&src));
        (answer.unwrap().values, count)
    };
    let (_, baseline) = observe(false);
    assert!(baseline > 0);
    let (result, writes) = observe(true);
    assert_eq!(result, [expected]);
    assert_eq!(writes, baseline);
}

#[test]
fn scalar_write_string_preserves_storage() {
    check_scalar_write("make-string", "string-set!", "string-ref", "#\\z", "#\\x7a");
}

#[test]
fn scalar_write_vector_preserves_storage() {
    check_scalar_write(
        "make-vector",
        "vector-set!",
        "vector-ref",
        "'value",
        "value",
    );
}

#[test]
fn scalar_write_bytevector_preserves_storage() {
    check_scalar_write(
        "make-bytevector",
        "bytevector-u8-set!",
        "bytevector-u8-ref",
        "255",
        "255",
    );
}

#[test]
fn string_views_do_not_allocate_a_copy_of_the_input_buffer() {
    let run = |body: &str| {
        let mut vm = Vm::default();
        let program = format!("(let ((s (make-string {PAYLOAD} #\\a))) {body})");
        let (answer, allocations) =
            measured_size(PAYLOAD * size_of::<char>(), || vm.eval(&program));
        (answer.unwrap().values, allocations)
    };
    let (_, baseline) = run("(string-length s)");
    assert!(baseline > 0);
    for (body, expected, extra) in [
        ("(substring s 3 4)", "\"a\"", 0),
        ("(string<? s \"b\")", "#t", 0),
        ("(string-length (string-copy s))", "50297", 1),
        ("(string-length (string-append s \"!\"))", "50298", 0),
    ] {
        let (values, allocations) = run(body);
        assert_eq!(values, [expected], "{body}");
        assert_eq!(allocations, baseline + extra, "{body}");
    }
}
#[test]
fn bytevector_fields_and_copies_preserve_storage() {
    let observe = |mutation: &str| {
        let mut vm = Vm::default();
        let source = format!(
            "(import (rnrs)) (let* ((a (make-bytevector {PAYLOAD} 0)) (b (make-bytevector {PAYLOAD} 255))) {mutation} (bytevector-u8-ref a 1))"
        );
        let (answer, count) = measured_range(PAYLOAD, usize::MAX, || vm.eval(&source));
        (answer.unwrap().values, count)
    };
    let (_, baseline) = observe("#f");
    assert!(baseline >= 2);
    for (mutation, expected) in [
        ("(bytevector-u16-set! a 0 258 (endianness big))", "2"),
        ("(bytevector-sint-set! a 0 -2 (endianness little) 7)", "255"),
        (
            "(bytevector-ieee-single-set! a 0 1.0 (endianness big))",
            "128",
        ),
        ("(bytevector-copy! b 8 a 1 1)", "255"),
        ("(bytevector-copy! a 0 a 1 130)", "0"),
        ("(bytevector-copy! a 1 b 1 0)", "0"),
    ] {
        let (values, actual) = observe(mutation);
        assert_eq!(values, [expected], "{mutation}");
        assert_eq!(actual, baseline, "{mutation}");
    }
}
fn read_count(source: &str) -> usize {
    let (forms, count) = measured(|| {
        DatumReader::new("input.ss", source, Limits::default())
            .unwrap()
            .read_all()
            .unwrap()
    });
    // Calibrate the detector independently of the Reader's ownership strategy.
    let (cloned, forced) = measured(|| forms.clone());
    assert_eq!(forms, cloned);
    assert!(
        forced > 0,
        "cloning these parsed forms must copy the long literal"
    );
    count
}
fn quoted() -> String {
    format!("\"{}\"", "x".repeat(PAYLOAD))
}
#[test]
fn registration_retains_the_reader_tree_without_copying_the_literal() {
    let source = format!("(library (custom) (export) (import (rnrs)) {})", quoted());
    let expected = read_count(&source);
    let mut vm = Vm::default();
    let (result, copies) = measured(|| vm.add_library_source_named("input.ss", &source));
    result.unwrap();
    assert_eq!(copies, expected);
}
#[test]
fn rejected_submission_does_not_copy_registered_library_locations() {
    let mut vm = Vm::default();
    vm.add_library_source(BAD_LIBRARY).unwrap();
    vm.add_library_source(&format!(
        "(library (other) (export) (import (rnrs)) {})",
        quoted()
    ))
    .unwrap();
    for _ in 0..2 {
        let (result, copies) = measured(|| vm.start_named("input.ss", "42"));
        assert!(result.unwrap_err().message.contains("Reserved standard"));
        assert_eq!(copies, 0);
    }
}
#[test]
fn rejected_submission_does_not_copy_parsed_program_forms() {
    let mut vm = Vm::default();
    vm.add_library_source(BAD_LIBRARY).unwrap();
    let source = quoted();
    let expected = read_count(&source);
    assert_eq!(
        expected, 0,
        "a top-level literal moves into its located form"
    );
    let (result, copies) = measured(|| vm.start_named("input.ss", &source));
    assert!(result.unwrap_err().message.contains("Reserved standard"));
    assert_eq!(copies, expected);
}
#[test]
fn inspector_does_not_duplicate_program_or_library_forms() {
    let source = quoted();
    let library = format!(
        "(library (rnrs custom) (export) (import (rnrs)) {})",
        quoted()
    );
    let expected = read_count(&source) + read_count(&library);
    let libraries = BTreeMap::from([("lib.ss".into(), library)]);
    for inspect in [
        CompilationInspector::inspect,
        CompilationInspector::disassemble,
    ] {
        let (result, copies) = measured(|| {
            inspect(
                "input.ss",
                &source,
                &libraries,
                Limits::default(),
                Cancellation::default(),
            )
        });
        assert!(result.unwrap_err().message.contains("Reserved standard"));
        assert_eq!(copies, expected);
    }
}
