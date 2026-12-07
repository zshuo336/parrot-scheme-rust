use parrot_scheme_rust::{ErrorKind, LibrarySet, Limits, Vm};

fn selected(names: &[&str]) -> Vm {
    Vm::with_libraries(Limits::default(), LibrarySet::only(names).unwrap()).unwrap()
}

fn same(names: &[&str], program: &str) {
    let expected = Vm::default().eval(program).unwrap();
    let actual = selected(names).eval(program).unwrap();
    assert_eq!(actual.values, expected.values, "{program}");
    assert_eq!(actual.output, expected.output, "{program}");
    assert_eq!(actual.exit_status, expected.exit_status, "{program}");
}

#[test]
fn selection_is_validated_and_base_is_always_present() {
    assert!(LibrarySet::default().is_full());
    assert_eq!(
        LibrarySet::only(&["missing"]).unwrap_err().kind,
        ErrorKind::Library
    );
    assert_eq!(LibrarySet::only(&[]).unwrap().names(), ["base"]);
    let config = LibrarySet::only(&["lists", "lists"]).unwrap();
    assert_eq!(config.names(), ["base", "lists"]);
    assert!(!config.contains("rnrs"));
    assert!(!config.contains("io ports"));
    assert!(!LibrarySet::default().contains("missing"));
}

#[test]
fn base_control_numbers_lists_and_multiple_values_match_full() {
    for program in [
        "(+ 9223372036854775807 1/2)",
        "(map (lambda (x) (+ x 1)) '(1 2 3))",
        "(let loop ((n 1000) (a 0)) (if (= n 0) a (loop (- n 1) (+ a 1))))",
        "(call-with-values (lambda () (values 19 23)) +)",
        "(call/cc (lambda (k) (k 42)))",
        "(let ((map 42)) (vector-map (lambda (x) (+ x 1)) '#(1 2)))",
    ] {
        same(&[], program);
    }
}

#[test]
fn disabled_imports_fail_before_execution_and_vm_recovers() {
    let mut vm = selected(&[]);
    for program in [
        "(import (rnrs)) 42",
        "(import (rnrs io ports)) 42",
        "(import (only (rnrs io ports) open-string-input-port)) 42",
        "(import (rename (rnrs lists) (filter f))) 42",
        "(import (for (rnrs eval) expand)) 42",
    ] {
        assert_eq!(
            vm.eval(program).unwrap_err().kind,
            ErrorKind::Library,
            "{program}"
        );
        assert_eq!(vm.eval("(+ 19 23)").unwrap().values, ["42"]);
    }
}

#[test]
fn enabled_import_combinators_and_versions_match_full() {
    same(
        &["lists"],
        "(import (rnrs base (6)) (prefix (only (rnrs lists (6)) filter) l:)) (l:filter odd? '(1 2 3 4))",
    );
    same(
        &["lists"],
        "(import (rnrs base) (rename (only (rnrs lists) fold-left) (fold-left fold))) (fold + 0 '(19 23))",
    );
}

#[test]
fn lexical_bindings_can_reuse_disabled_library_names() {
    same(&[], "(let ((filter (lambda (x) (+ x 1)))) (filter 41))");
    let mut vm = selected(&[]);
    assert!(vm.eval("(filter odd? '(1 2))").is_err());
    assert!(vm.eval("(open-string-input-port \"x\")").is_err());
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn libraries_with_transitive_private_helpers_match_full() {
    same(
        &["lists", "sorting"],
        "(list-sort < (filter odd? '(9 4 3 2 1)))",
    );
    same(
        &["hashtables"],
        "(let ((h (make-eqv-hashtable))) (hashtable-set! h 7 42) (hashtable-ref h 7 0))",
    );
    same(
        &["enums"],
        "(let* ((e (make-enumeration '(a b))) (f (enum-set-constructor e))) (enum-set->list (f '(b))))",
    );
}

#[test]
fn records_and_opaque_runtime_dependencies_match_full() {
    same(
        &["records syntactic"],
        "(let () (define-record-type point (fields x y)) (let ((p (make-point 19 23))) (+ (point-x p) (point-y p))))",
    );
}

#[test]
fn io_private_dispatch_and_incremental_datum_reader_match_full() {
    for program in [
        "(get-datum (open-string-input-port \"(a 42)\"))",
        "(call-with-values open-string-output-port (lambda (p extract) (put-string p \"hello\") (extract)))",
        "(let* ((p (open-string-input-port \"hello\\nworld\"))) (list (get-line p) (get-string-all p)))",
        "(call-with-string-output-port (lambda (p) (put-datum p '(19 23))))",
    ] {
        same(&["io ports"], program);
    }
}

#[test]
fn eval_environment_cannot_reenable_disabled_libraries() {
    same(
        &["eval", "lists"],
        "(import (rnrs base) (rnrs eval)) (eval '(map (lambda (x) (+ x 1)) '(1 2)) (environment '(rnrs base)))",
    );
    let mut vm = selected(&["eval"]);
    assert!(vm.eval("(environment '(rnrs io ports))").is_err());
    assert_eq!(
        vm.eval("(eval '(+ 19 23) (environment '(rnrs base)))")
            .unwrap()
            .values,
        ["42"]
    );
}

#[test]
fn procedural_macro_vm_uses_same_library_selection() {
    same(
        &["syntax-case"],
        "(let-syntax ((m (lambda (stx) (syntax-case stx () ((_ x) #'(+ x 1)))))) (m 41))",
    );
    let mut vm = selected(&["syntax-case"]);
    assert!(
        vm.eval("(let-syntax ((m (lambda (stx) (filter odd? '(1)) #'42))) (m))")
            .is_err()
    );
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn user_library_reexports_cannot_bypass_profile() {
    let mut vm = selected(&[]);
    vm.add_library_source("(library (hidden) (export filter) (import (rnrs lists)))")
        .unwrap();
    assert_eq!(
        vm.eval("(import (rnrs base) (hidden)) 42")
            .unwrap_err()
            .kind,
        ErrorKind::Library
    );
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn reduced_profile_retains_fewer_code_objects_after_gc() {
    let full = Vm::default().eval("42").unwrap().statistics;
    let reduced = selected(&[]).eval("42").unwrap().statistics;
    assert!(
        reduced.code_functions < full.code_functions,
        "reduced={} full={}",
        reduced.code_functions,
        full.code_functions
    );
    assert!(reduced.code_instructions < full.code_instructions);
    assert!(reduced.heap_objects < full.heap_objects);
}

#[test]
fn every_library_selection_installs_all_declared_values() {
    let names = LibrarySet::default().names();
    for name in names {
        let mut vm = selected(&[name]);
        let source = format!("(import (rnrs base) (rnrs {name})) 42");
        assert_eq!(vm.eval(&source).unwrap().values, ["42"], "{name}");
    }
}

#[test]
fn full_explicit_selection_accepts_composite_programs() {
    let names = LibrarySet::default().names();
    same(&names, "(import (rnrs)) (fold-left + 0 '(19 23))");
}

#[test]
fn runtime_environment_with_one_source_form_uses_synthesized_imports() {
    same(&["eval"], "(eval '(+ 19 23) (environment '(rnrs base)))");
}

#[test]
fn implicit_program_definitions_and_rebinding_preserve_full_semantics() {
    same(&[], "(define map 42) map");
    same(&[], "(define x 19) (set! x (+ x 23)) x");
    same(&[], "(define (filter x) (+ x 1)) (filter 41)");
    same(
        &[],
        "(define-syntax twice (syntax-rules () ((_ x) (+ x x)))) (twice 21)",
    );
}

#[test]
fn disabled_syntax_is_not_enabled_by_implicit_program_mode() {
    let mut vm = selected(&[]);
    for source in [
        "(define-record-type point (fields x))",
        "(let-syntax ((m (lambda (x) (syntax-case x () ((_ x) #'x))))) (m 42))",
    ] {
        assert!(vm.eval(source).is_err(), "{source}");
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[cfg(feature = "std")]
#[test]
fn engine_fibers_and_interaction_keep_the_configured_libraries() {
    use parrot_scheme_rust::{Engine, EngineConfig, FiberState};
    let mut engine = Engine::with_libraries(
        EngineConfig::default(),
        LibrarySet::only(&["lists"]).unwrap(),
    );
    let fiber = engine.start("(fold-left + 0 '(19 23))").unwrap();
    while !fiber.run_slice(128).unwrap().is_terminal() {}
    assert_eq!(fiber.state(), FiberState::Succeeded);
    assert_eq!(fiber.result().unwrap().values, ["42"]);
    assert_eq!(
        engine
            .start("(import (rnrs io ports)) 42")
            .err()
            .unwrap()
            .kind,
        ErrorKind::Library
    );
    let session = engine.interaction().unwrap();
    assert_eq!(
        session
            .evaluate("profile.ss", "(define x 19) (+ x 23)")
            .unwrap()
            .values,
        ["42"]
    );
    assert!(
        session
            .evaluate("bad.ss", "(import (rnrs io ports))")
            .is_err()
    );
    assert_eq!(
        session.evaluate("resume.ss", "(+ x 23)").unwrap().values,
        ["42"]
    );
    engine.close().unwrap();
}

#[cfg(feature = "std")]
#[test]
fn executor_uses_profile_on_its_owner_thread_and_recovers_after_rejection() {
    use parrot_scheme_rust::{EngineConfig, SchemeExecutor};
    let executor = SchemeExecutor::with_libraries(
        EngineConfig::default(),
        LibrarySet::only(&[]).unwrap(),
        2,
        1,
        128,
    )
    .unwrap();
    let timeout = std::time::Duration::from_secs(10);
    assert_eq!(
        executor
            .submit("(+ 19 23)")
            .unwrap()
            .wait(timeout)
            .unwrap()
            .values,
        ["42"]
    );
    assert!(
        executor
            .submit("(import (rnrs io ports)) 42")
            .unwrap()
            .wait(timeout)
            .is_err()
    );
    assert_eq!(
        executor.submit("42").unwrap().wait(timeout).unwrap().values,
        ["42"]
    );
    executor.close();
    assert!(
        executor
            .await_termination(std::time::Duration::from_secs(10))
            .unwrap()
    );
}
