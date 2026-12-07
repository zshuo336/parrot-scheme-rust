use parrot_scheme_rust::{Cancellation, Engine, EngineConfig, ErrorKind, Limits, ValueKind, Vm};
const IMPORT: &str = "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) ";
fn evaluate(source: &str) -> parrot_scheme_rust::Evaluation {
    Vm::default().eval(source).unwrap()
}
#[test]
fn display_exit_and_unspecified_are_scoped_to_each_evaluation() {
    let mut vm = Vm::default();
    let result = vm.eval_named("display.ss", "(display \"Hello World\\n\") (display '(\"hello\" 42)) (newline) ((lambda () (exit 7))) (display \"unreachable\")").unwrap();
    assert_eq!(result.output, "Hello World\n(hello 42)\n");
    assert_eq!(result.exit_status, Some(7));
    assert_eq!(
        vm.value_kind(&result.objects[0]).unwrap(),
        ValueKind::Unspecified
    );
    assert_eq!(vm.eval_named("again", "1").unwrap().values, ["1"]);
    assert_eq!(
        vm.eval_named("exit", "(exit)").unwrap().exit_status,
        Some(0)
    );
    assert_eq!(
        vm.eval_named("exit", "(exit #f)").unwrap().exit_status,
        Some(1)
    );
}
#[test]
fn direct_and_mutual_tail_calls_keep_one_frame() {
    let result = evaluate("(define (sum n a) (if (= n 0) a (sum (- n 1) (+ a n)))) (sum 100000 0)");
    assert_eq!(result.values, ["5000050000"]);
    assert_eq!(result.statistics.max_frames, 1);
    let result = evaluate(
        "(define (even n) (if (= n 0) #t (odd (- n 1)))) (define (odd n) (if (= n 0) #f (even (- n 1)))) (even 100001)",
    );
    assert_eq!(result.values, ["#f"]);
    assert_eq!(result.statistics.max_frames, 1);
}
#[test]
fn budget_exhaustion_and_precancellation_leave_engine_reusable() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            instructions: 1000,
            ..Default::default()
        },
        ..Default::default()
    });
    assert_eq!(
        engine
            .evaluate_named("loop.scm", "(define (loop) (loop)) (loop)")
            .unwrap_err()
            .kind,
        ErrorKind::Resource
    );
    assert_eq!(
        engine.evaluate_named("ok.scm", "(+ 1 2)").unwrap().values,
        ["3"]
    );
    let token = Cancellation::default();
    token.cancel();
    assert_eq!(
        engine
            .start_with("(+ 1 2)", 100, token, vec!["cancel.scm".into()])
            .err()
            .unwrap()
            .kind,
        ErrorKind::Cancelled
    );
    let error = engine.evaluate_named("test.scm", "(+ 1 #t)").unwrap_err();
    assert!(error.to_string().contains("test.scm"));
}
#[test]
fn eval_initializes_once_and_shares_library_cells() {
    let mut vm = Vm::default();
    vm.add_library_source("(library (state) (export next) (import (rnrs)) (define n 0) (define (next) (set! n (+ n 1)) n) (display 'init))").unwrap();
    let first = vm.eval(&format!("{IMPORT}(define a (environment '(rnrs) '(state))) (define b (environment '(rnrs) '(state))) (list (eval '(next) a) (eval '(next) b) (eval '(next) a))")).unwrap();
    assert_eq!(first.values, ["(1 2 3)"]);
    assert_eq!(first.output, "init");
    let second = vm.eval("(import (rnrs) (rnrs eval) (state)) (list (next) (eval '(next) (environment '(state))))").unwrap();
    assert_eq!(second.values, ["(1 2)"]);
    assert_eq!(second.output, "init");
}
#[test]
fn dynamic_eval_shares_dispatch_budget_cancellation_and_bounded_frames() {
    let mut vm = Vm::new(Limits {
        instructions: 5000,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval(&format!(
            "{IMPORT}(eval '(let loop () (loop)) (environment '(rnrs)))"
        ))
        .unwrap_err()
        .kind,
        ErrorKind::Resource
    );
    let result = evaluate(&format!(
        "{IMPORT}(eval '(let loop ((n 100000)) (if (= n 0) n (loop (- n 1)))) (environment '(rnrs)))"
    ));
    assert_eq!(result.values, ["0"]);
    assert!(result.statistics.max_frames < 10);
    let token = Cancellation::default();
    token.cancel();
    vm.set_cancellation(token).unwrap();
    assert_eq!(
        vm.eval(&format!("{IMPORT}(eval 1 (environment))"))
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
}
#[test]
fn r5rs_dynamic_eval_shares_output_and_budget() {
    let source = "(import (rnrs) (rnrs eval) (rnrs r5rs)) ";
    assert_eq!(
        evaluate(&format!(
            "{source}(eval '(display \"ok\") (scheme-report-environment 5))"
        ))
        .output,
        "ok"
    );
    let mut vm = Vm::new(Limits {
        instructions: 5000,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval(&format!(
            "{source}(eval '(let loop () (loop)) (scheme-report-environment 5))"
        ))
        .unwrap_err()
        .kind,
        ErrorKind::Resource
    );
}
#[test]
fn derived_syntax_preserves_unspecified_multiple_values_and_tail_frames() {
    let mut vm = Vm::default();
    let result = vm.eval("(define x) x").unwrap();
    assert_eq!(
        vm.value_kind(&result.objects[0]).unwrap(),
        ValueKind::Unspecified
    );
    assert_eq!(evaluate("(and #t (values 1 2))").values, ["1", "2"]);
    let result = evaluate("(let loop ((n 10000)) (or (= n 0) (loop (- n 1))))");
    assert_eq!(result.values, ["#t"]);
    assert_eq!(result.statistics.max_frames, 2);
    let result = evaluate("(define (f n) (if (= n 0) 0 (apply f (list (- n 1))))) (f 10000)");
    assert_eq!(result.values, ["0"]);
    assert_eq!(result.statistics.max_frames, 1);
}
#[test]
fn macro_forms_preserve_multivalues_and_tail_frame_bounds() {
    assert_eq!(
        evaluate("(import (rnrs)) (define-syntax v (identifier-syntax (values 1 2))) v").values,
        ["1", "2"]
    );
    let result = evaluate(
        "(import (rnrs)) (define-syntax recur (identifier-syntax loop)) (define (loop n) (if (= n 0) n (recur (- n 1)))) (loop 100000)",
    );
    assert_eq!(result.values, ["0"]);
    assert!(result.statistics.max_frames < 20);
    assert_eq!(
        evaluate("(import (rnrs)) (syntax-case #'x () (_ (values 1 2)))").values,
        ["1", "2"]
    );
    let result = evaluate(
        "(import (rnrs)) (define (loop n) (syntax-case n () (x (if (= n 0) n (loop (- n 1)))))) (loop 10000)",
    );
    assert_eq!(result.values, ["0"]);
    assert!(result.statistics.max_frames < 20);
    let result =
        evaluate("(import (rnrs)) (let-syntax ((m (syntax-rules () ((_) (values 1 2))))) (m))");
    assert_eq!(result.values, ["1", "2"]);
    let result = evaluate(
        "(import (rnrs)) (let loop ((n 10000)) (let-syntax ((again (syntax-rules () ((_ n) (loop n))))) (if (= n 0) (values 1 2) (again (- n 1)))))",
    );
    assert_eq!(result.values, ["1", "2"]);
    assert!(result.statistics.max_frames <= 2);
}
#[test]
fn promise_and_hashtable_callbacks_cannot_escape_dispatch_budget() {
    for source in [
        "(import (rnrs) (rnrs r5rs)) (define p (delay (force p))) (force p)",
        "(import (rnrs)) (hashtable-ref (make-hashtable (lambda (key) (let loop () (loop))) eq?) 'x #f)",
    ] {
        let mut vm = Vm::new(Limits {
            instructions: 50000,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(vm.eval(source).unwrap_err().kind, ErrorKind::Resource);
    }
}
#[test]
fn expansion_output_and_error_streams_precede_runtime_output() {
    let result = evaluate(
        "(import (for (rnrs) run expand) (rnrs mutable-pairs)) (define-syntax m (begin (display \"init;\") (lambda (s) (display \"expand;\") #'42))) (display \"runtime;\") (m)",
    );
    assert_eq!(result.values, ["42"]);
    assert_eq!(result.output, "init;expand;runtime;");
    let result = evaluate(
        "(import (for (rnrs) run expand)) (define-syntax m (lambda (s) (display \"macro-error\" (current-error-port)) #'42)) (display \"runtime\") (m)",
    );
    assert_eq!(result.output, "runtime");
    assert_eq!(result.error_output, "macro-error");
}
#[test]
fn rejected_library_exports_never_schedule_initializers_later() {
    let mut vm = Vm::default();
    vm.add_library_source("(library (invalid) (export missing) (import (for (rnrs) run expand)) (define-syntax m (lambda (s) #'42)) (display \"invalid-body\"))").unwrap();
    let result = vm.eval("(import (rnrs) (rnrs eval)) (let ((result (guard (c (else 'rejected)) (environment '(invalid))))) (environment '(rnrs)) result)").unwrap();
    assert_eq!(result.values, ["rejected"]);
    assert_eq!(result.output, "");
}
#[test]
fn expansion_helpers_initialize_once_in_dependency_order() {
    let result = evaluate(
        "(library (helper) (export twice) (import (rnrs)) (define secret 21) (define (twice n) (+ n secret)) (display 'helper)) (import (rnrs) (for (helper) expand)) (define-syntax answer (lambda (stx) (datum->syntax #'answer (twice 21)))) (answer)",
    );
    assert_eq!(result.values, ["42"]);
    assert_eq!(result.output, "helper");
    let result = evaluate(
        "(library (a) (export value) (import (rnrs)) (define value 40) (display 'a)) (library (b) (export add) (import (rnrs) (a)) (define (add n) (+ n value)) (display 'b)) (library (relay) (export add) (import (for (b) expand))) (import (rnrs) (relay) (for (prefix (b) b:) expand)) (define-syntax result (lambda (stx) (datum->syntax #'result (+ (add 1) (b:add 2))))) (result)",
    );
    assert_eq!(result.values, ["83"]);
    assert_eq!(result.output, "ab");
}
#[test]
fn incomplete_dynamic_initialization_cannot_run_dependent_bodies() {
    let mut vm = Vm::default();
    for library in [
        "(library (bad) (export value) (import (rnrs)) (define value 42) (display 'bad) (error #f \"failure\"))",
        "(library (after) (export value) (import (rnrs) (bad)) (display 'after))",
        "(library (good) (export n) (import (rnrs)) (define n 7))",
    ] {
        vm.add_library_source(library).unwrap();
    }
    let result = vm.eval("(import (rnrs) (rnrs eval)) (list (guard (c (else 'failed)) (environment '(after))) (guard (c ((assertion-violation? c) 'incomplete)) (environment '(bad))) (eval 'n (environment '(good))))").unwrap();
    assert_eq!(result.values, ["(failed incomplete 7)"]);
    assert_eq!(result.output, "bad");
}
#[test]
fn record_descriptor_registries_are_separate_between_evaluations() {
    let mut engine = Engine::default();
    let source = "(import (rnrs)) (define-record-type item (nongenerative same-id) (fields x)) (record-type-descriptor item)";
    let first = engine.evaluate_named("first", source).unwrap();
    let second = engine.evaluate_named("second", source).unwrap();
    assert_ne!(first.objects[0], second.objects[0]);
}

#[test]
fn dependencies_initialize_once_in_order_and_unimported_libraries_stay_idle() {
    let mut vm = Vm::default();
    for source in [
        "(library (a) (export value) (import (rnrs base) (rnrs io simple)) (define value (begin (display 'a) 1)))",
        "(library (b) (export value) (import (a) (only (rnrs base) quote) (rnrs io simple)) (display 'b))",
        "(library (c) (export value) (import (a) (only (rnrs base) quote) (rnrs io simple)) (display 'c))",
        "(library (unused) (export) (import (rnrs base)) (error #f \"Must not run\"))",
    ] {
        vm.add_library_source(source).unwrap();
    }
    let result = vm
        .eval("(import (rnrs base) (b) (c)) (+ value value)")
        .unwrap();
    assert_eq!(result.values, ["2"]);
    assert_eq!(result.output, "abc");
    let result = vm
        .eval("(import (rnrs io ports)) make-custom-binary-input-port")
        .unwrap();
    assert_eq!(
        vm.value_kind(&result.objects[0]).unwrap(),
        ValueKind::Procedure
    );
}

#[test]
fn all_original_invalid_quasiquote_scalar_and_tail_forms_are_compile_errors() {
    for source in [
        "`(unquote)",
        "`(unquote 1 2)",
        "`(unquote-splicing)",
        "`(unquote-splicing '(1))",
        "`(a . (unquote 1 2))",
        "`(a unquote)",
        "`(a unquote 1 2)",
        "`((unquote 1 . 2))",
        "`((unquote-splicing '(1) . 2))",
        "`#(unquote x)",
        "`(quasiquote 1 2)",
        "`#(quasiquote)",
        "`unquote",
    ] {
        assert_eq!(
            Vm::default().eval(source).unwrap_err().kind,
            ErrorKind::Compile,
            "{source}"
        );
    }
}

#[test]
fn official_mvlet_rejects_duplicate_identifiers_through_expansion_helpers() {
    let source = "(library (my-helpers id-stuff) (export find-dup) (import (rnrs)) (define (find-dup l) (and (pair? l) (let loop ((rest (cdr l))) (cond ((null? rest) (find-dup (cdr l))) ((bound-identifier=? (car l) (car rest)) (car rest)) (else (loop (cdr rest)))))))) (library (my-helpers values-stuff) (export mvlet) (import (rnrs) (for (my-helpers id-stuff) expand)) (define-syntax mvlet (lambda (stx) (syntax-case stx () ((_ ((id ...) expr) body0 body ...) (not (find-dup #'(id ...))) #'(call-with-values (lambda () expr) (lambda (id ...) body0 body ...))))))) (library (let-div) (export let-div) (import (rnrs) (my-helpers values-stuff) (rnrs r5rs)) (define (quotient+remainder n d) (let ((q (quotient n d))) (values q (- n (* q d))))) (define-syntax let-div (syntax-rules () ((_ n d (q r) body0 body ...) (mvlet ((q r) (quotient+remainder n d)) body0 body ...))))) (import (rnrs) (let-div)) (let-div 17 5 (q r) (list q r))";
    assert_eq!(
        Vm::default()
            .eval(&source.replace("(q r) (list q r)", "(q q) (list q q)"))
            .unwrap_err()
            .kind,
        ErrorKind::Syntax
    );
}

#[test]
fn completed_library_continuation_and_recursive_expansion_have_precise_failures() {
    let source = "(library (init) (export resume) (import (rnrs)) (define saved #f) (define (resume) (saved 7)) (call/cc (lambda (k) (set! saved k) 1))) (import (rnrs) (init)) (resume)";
    let error = Vm::default().eval(source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Assertion);
    assert!(
        error
            .message
            .contains("initialization continuation reentered")
    );
    let mut vm = Vm::default();
    vm.add_library_source("(library (recursive) (export again) (import (rnrs) (for (rnrs eval) expand)) (define-syntax again (lambda (stx) (eval '(again) (environment '(rnrs) '(recursive))) #'0)))").unwrap();
    let error = vm
        .eval_named("depth.ss", "(import (recursive)) (again)")
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Restriction);
    assert!(error.message.contains("activation depth limit"));
    assert_eq!(
        vm.eval_named("after.ss", "(+ 40 2)").unwrap().values,
        ["42"]
    );
}
