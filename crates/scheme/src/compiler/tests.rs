use super::*;
use alloc::format;
use num_bigint::BigInt;
fn imports(libraries: &str, specs: &str) -> crate::libraries::Imports {
    let limits = Limits::default();
    let source = format!("{libraries}(import {specs}) 0");
    let forms = crate::read(&source, &limits).unwrap();
    compile_libraries(&forms, &limits, &[], &mut Expansion::default(), &[])
        .unwrap()
        .imports
        .unwrap()
}
fn levels(numbers: &[i64]) -> BTreeSet<BigInt> {
    numbers.iter().map(|n| BigInt::from(*n)).collect()
}
#[test]
fn standard_alias_phase_sets_preserve_binding_identity() {
    let scope = imports(
        "",
        "(rnrs base) (prefix (only (rnrs) +) all:) (for (rename (only (rnrs base) +) (+ sum)) expand (meta -3)) (only (rnrs) +)",
    );
    assert_eq!(scope["+"].phases, levels(&[0, 1]));
    assert_eq!(scope["all:+"].phases, levels(&[0, 1]));
    assert_eq!(scope["sum"].phases, levels(&[1, -3]));
    assert_eq!(scope["syntax-rules"].phases, levels(&[1]));
    assert_eq!(scope["set!"].phases, levels(&[0, 1]));
    assert_eq!(scope["+"].canonical, scope["sum"].canonical);
    assert_eq!(scope["sum"].canonical, scope["all:+"].canonical);
}
#[test]
fn reexports_add_huge_exact_integer_phase_levels() {
    let libraries = "(library (source) (export n) (import (rnrs)) (define n 7)) (library (relay) (export (rename (x public))) (import (for (rename (only (source) n) (n x)) (meta -2) expand))) ";
    let huge: BigInt = "999999999999999999999999999999".parse().unwrap();
    let scope = imports(
        libraries,
        &format!("(for (prefix (except (relay)) p:) (meta 3) (meta {huge}))"),
    );
    assert_eq!(
        scope["p:public"].phases,
        [1.into(), 4.into(), &huge - 2, &huge + 1]
            .into_iter()
            .collect()
    );
}
#[test]
fn empty_import_levels_keep_bindings_with_empty_phase_sets() {
    assert!(imports("", "(for (rnrs))")["+"].phases.is_empty());
}

#[test]
fn compiled_program_and_later_compilation_retain_cancellation() {
    let token = crate::Cancellation::default();
    let mut expansion = Expansion::default();
    expansion.cancellation = token.clone();
    let limits = Limits::default();
    let forms = crate::read("(import (rnrs)) 42", &limits).unwrap();
    let program = compile_libraries(&forms, &limits, &[], &mut expansion, &[]).unwrap();
    token.cancel();
    assert_eq!(program.verify().unwrap_err().kind, ErrorKind::Cancelled);
    let forms = crate::read("(+ 1 2)", &limits).unwrap();
    assert_eq!(
        compile_libraries(&forms, &limits, &[], &mut expansion, &[])
            .err()
            .unwrap()
            .kind,
        ErrorKind::Cancelled
    );
}

#[test]
fn retained_syntax_rules_poll_the_defining_cancellation_before_matching() {
    let limits = Limits::default();
    let mut expansion = Expansion::default();
    let token = expansion.cancellation.clone();
    let mut compiler = Compiler {
        interactive: false,
        locations: BTreeMap::new(),
        location: None,
        epoch: 1,
        functions: vec![Function::default()],
        scopes: Vec::new(),
        limits: &limits,
        count: 0,
        recursion: 0,
        identifiers: BTreeSet::new(),
        introductions: BTreeMap::new(),
        fresh: 0,
        expansion_work: 0,
        record_scopes: vec![BTreeMap::new()],
        imports: None,
        globals: BTreeSet::new(),
        global_slots: BTreeMap::new(),
        namespace: None,
        realm: Realm::default(),
        loading: BTreeSet::new(),
        macro_scopes: vec![SyntaxScope::default()],
        macros: Vec::new(),
        pattern_scopes: Vec::new(),
        expansion: &mut expansion,
        transformer_depth: 0,
        initializers: BTreeMap::new(),
        executor: None,
        reentrant: false,
    };
    let source = crate::read("(syntax-rules () ((_ x ...) (list x ...)))", &limits).unwrap();
    let rules =
        syntax_rules::Transformer::parse(&mut compiler, &Datum::from_runtime(&source[0])).unwrap();
    let input = crate::read("(m 1 2)", &limits).unwrap();
    token.cancel();
    assert_eq!(
        rules
            .expand(&mut compiler, &Datum::from_runtime(&input[0]))
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
}
