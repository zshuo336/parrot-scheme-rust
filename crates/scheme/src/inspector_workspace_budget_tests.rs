use super::*;
use crate::{ErrorKind, ResourceLimits};

#[test]
fn inspection_verifies_the_compiled_program_once() {
    let source = "(if #t (+ 1 2) 0)";
    let name = "verification.ss";
    let mut limits = Limits::default();
    let budget = ResourceBudget::new(limits.resources).unwrap();
    budget
        .source(name, source, &crate::Cancellation::default())
        .unwrap();
    let mut reader = crate::DatumReader::new(name, source, limits.clone()).unwrap();
    reader.budget = Some(budget.clone());
    let mut expansion = compiler::Expansion::default();
    expansion.budget = Some(budget.clone());
    expansion.locations = reader.read_all().unwrap();
    compiler::compile_libraries(&limits, &[], &mut expansion, &[]).unwrap();
    limits.resources.work_units = budget.usage().work_units;

    let inspect = |limits| {
        CompilationInspector::inspect(
            name,
            source,
            &BTreeMap::new(),
            limits,
            Cancellation::default(),
        )
    };
    assert!(inspect(limits.clone()).unwrap().bytecode().is_empty());
    limits.resources.work_units -= 1;
    assert_eq!(inspect(limits).unwrap_err().kind, ErrorKind::Resource);
}

fn collector(work: u64) -> Collector {
    Collector {
        state: Mutex::new(State::default()),
        budget: ResourceBudget::new(ResourceLimits {
            allocation_bytes: 1 << 20,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: work,
        })
        .unwrap(),
        cancellation: Cancellation::default(),
    }
}

#[test]
fn identity_checks_key_scan_work_before_inserting() {
    let collector = collector(100);
    let mut state = State::default();
    let result = collector.identity(&mut state, "key".repeat(4096));
    assert!(matches!(result, Err(error) if error.kind == ErrorKind::Resource));
    assert_eq!(state.identities.len(), 0);
    assert_eq!(collector.budget.usage().allocation_bytes, 0);
}

#[test]
fn identity_observes_cancellation_before_lookup() {
    let collector = collector(100);
    let mut state = State::default();
    collector.identity(&mut state, "same".into()).unwrap();
    collector.cancellation.cancel();
    assert!(matches!(collector.identity(&mut state, "same".into()),
        Err(error) if error.kind == ErrorKind::Cancelled));
    assert_eq!(state.identities.len(), 1);
}

#[test]
fn bytecode_line_checks_scan_work_before_publish() {
    let collector = collector(100);
    let mut state = State::default();
    let result = collector.line(&mut state, "x".repeat(4096));
    assert!(matches!(result, Err(error) if error.kind == ErrorKind::Resource));
    assert!(state.bytecode.is_empty());
    assert_eq!(state.text, 0);
    assert_eq!(collector.budget.usage().allocation_bytes, 0);
}

#[test]
fn bytecode_line_observes_cancellation_before_scan() {
    let collector = collector(100);
    let mut state = State::default();
    collector.cancellation.cancel();
    assert!(matches!(collector.line(&mut state, "unchanged".into()),
        Err(error) if error.kind == ErrorKind::Cancelled));
    assert!(state.bytecode.is_empty());
    assert_eq!(state.text, 0);
}

#[test]
fn duplicate_identity_keeps_number_and_does_not_reallocate_entry() {
    let collector = collector(100);
    let mut state = State::default();
    let first = collector.identity(&mut state, "a".into()).unwrap();
    let allocation = collector.budget.usage().allocation_bytes;
    assert_eq!(first, collector.identity(&mut state, "a".into()).unwrap());
    assert_eq!(allocation, collector.budget.usage().allocation_bytes);
    assert_eq!(state.identities.len(), 1);
}

#[test]
fn bytecode_line_keeps_utf16_limit_and_content() {
    let collector = collector(100);
    let mut state = State::default();
    collector.line(&mut state, "a\u{1f600}".into()).unwrap();
    assert_eq!(state.text, 3);
    assert_eq!(state.bytecode, ["a\u{1f600}"]);
    state.text = TEXT_LIMIT - 1;
    collector.line(&mut state, "\u{1f600}".into()).unwrap();
    assert!(state.truncated);
    assert_eq!(state.bytecode.len(), 1);
}

#[test]
fn symbol_spelling_preserves_exact_budget_and_utf16_limit() {
    let name = "a \u{10400}\u{10ffff}";
    let expected = "a\\x20;\u{10400}\\x10ffff;";
    let units = expected.encode_utf16().count();
    for remaining in [units - 1, units] {
        let collector = collector(expected.len() as u64);
        let mut output = Rendered {
            text: "prefix".into(),
            units: TEXT_LIMIT - remaining,
        };
        let accepted = collector.append_symbol(&mut output, name).unwrap();
        assert_eq!(accepted, remaining == units);
        assert_eq!(collector.budget.usage().work_units, expected.len() as u64);
        if accepted {
            assert_eq!(output.text, alloc::format!("prefix{expected}"));
            assert_eq!(output.units, TEXT_LIMIT);
            assert_eq!(
                collector.budget.usage().allocation_bytes,
                4 * expected.len() as u64
            );
        } else {
            assert_eq!(output.text, "prefix");
            assert_eq!(collector.budget.usage().allocation_bytes, 0);
        }
    }
}

#[test]
fn symbol_spelling_rejects_short_work_budget_or_cancellation_before_copy() {
    for cancelled in [false, true] {
        let collector = collector(4);
        if cancelled {
            collector.cancellation.cancel();
        }
        let mut out = Rendered::default();
        let error = collector.append_symbol(&mut out, "a ").unwrap_err();
        assert_eq!(
            error.kind,
            if cancelled {
                ErrorKind::Cancelled
            } else {
                ErrorKind::Resource
            }
        );
        assert!(out.text.is_empty());
        assert_eq!(collector.budget.usage().allocation_bytes, 0);
        assert_eq!(collector.budget.usage().work_units, 0);
    }
}

#[test]
fn inspector_keeps_long_escaped_macro_names_and_repeated_binding_identities() {
    let prefix = "a".repeat(4096);
    let spelling = alloc::format!("{prefix}\\x20;z");
    let name = alloc::format!("{prefix} z");
    let source = alloc::format!(
        "(define-syntax m (syntax-rules () ((_ x) (let (({spelling} x)) {spelling})))) (m 42)"
    );
    let inspect = |limits| {
        CompilationInspector::inspect(
            "long-name.ss",
            &source,
            &BTreeMap::new(),
            limits,
            Cancellation::default(),
        )
    };
    let mut small = Limits::default();
    small.resources.work_units = 1;
    assert_eq!(inspect(small).unwrap_err().kind, ErrorKind::Resource);
    let result = inspect(Limits::default()).unwrap();
    assert!(!result.truncated);
    let step = &result.steps()[0];
    assert_eq!(step.keyword, "m");
    assert_eq!(
        step.output,
        alloc::format!("(let (({spelling} 42)) {spelling})")
    );
    let ids: Vec<_> = step
        .identifiers()
        .iter()
        .filter(|id| id.name == name)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0].reference_identity, ids[1].reference_identity);
    assert_eq!(ids[0].binding_identity, ids[1].binding_identity);
}
