use parrot_scheme_rust::Vm;

#[test]
fn repeated_reentry_retains_every_pending_operand_and_program_counter() {
    let result = Vm::default()
        .eval(concat!(
            "(define saved #f) (define phase 0) (define results '()) ",
            "(let ((value (+ 100 (call/cc (lambda (k) (set! saved k) 1)) 30))) ",
            "(set! results (cons value results))) (set! phase (+ phase 1)) ",
            "(cond ((= phase 1) (saved 2)) ((= phase 2) (saved 3))) (reverse results)",
        ))
        .unwrap();
    assert_eq!(result.values, ["(131 132 133)"]);
    assert!(result.output.is_empty());
}

#[test]
fn sibling_snapshots_retain_their_own_partially_evaluated_argument_lists() {
    let result = Vm::default()
        .eval(concat!(
            "(define first #f) (define second #f) ",
            "(define phase 0) (define results '()) ",
            "(let ((value (+ 100 (call/cc (lambda (k) (set! first k) 1)) ",
            "(call/cc (lambda (k) (unless second (set! second k)) 2))))) ",
            "(set! results (cons value results))) (set! phase (+ phase 1)) ",
            "(cond ((= phase 1) (first 10)) ((= phase 2) (second 20))) (reverse results)",
        ))
        .unwrap();
    assert_eq!(result.values, ["(103 112 121)"]);
    assert!(result.output.is_empty());
}

#[test]
fn operand_isolation_preserves_identity_and_mutation_of_scheme_values() {
    let result = Vm::default()
        .eval(concat!(
            "(define saved #f) (define box (vector 0)) ",
            "(define phase 0) (define results '()) (define same #t) ",
            "(let ((pair (cons box (call/cc (lambda (k) (set! saved k) 'initial))))) ",
            "(set! same (and same (eq? (car pair) box))) ",
            "(vector-set! box 0 (+ 1 (vector-ref box 0))) ",
            "(set! results (cons (vector-ref (car pair) 0) results))) ",
            "(set! phase (+ phase 1)) (when (< phase 3) (saved 'again)) ",
            "(list (reverse results) same)",
        ))
        .unwrap();
    assert_eq!(result.values, ["((1 2 3) #t)"]);
    assert!(result.output.is_empty());
}

#[test]
fn unused_later_captures_cannot_overwrite_an_older_saved_stack() {
    let result = Vm::default()
        .eval(concat!(
            "(define saved #f) (define phase 0) ",
            "(define captures 0) (define results '()) ",
            "(let ((value (+ 500 (call/cc (lambda (k) (set! saved k) 1))))) ",
            "(do ((i 0 (+ i 1))) ((= i 500)) ",
            "(call/cc (lambda (ignored) (set! captures (+ captures 1))))) ",
            "(set! results (cons value results))) ",
            "(set! phase (+ phase 1)) (when (= phase 1) (saved 200)) ",
            "(list (reverse results) captures)",
        ))
        .unwrap();
    assert_eq!(result.values, ["((501 700) 1000)"]);
    assert!(result.output.is_empty());
}

#[test]
fn multi_value_receivers_stay_independent_across_reentry() {
    let result = Vm::default()
        .eval(concat!(
            "(define saved #f) (define phase 0) (define results '()) ",
            "(call-with-values (lambda () (call/cc (lambda (k) (set! saved k) (values 1 2)))) ",
            "(lambda (a b) (set! results (cons (list a b) results)))) ",
            "(set! phase (+ phase 1)) (cond ((= phase 1) (saved 3 4)) ((= phase 2) (saved 5 6))) ",
            "(reverse results)",
        ))
        .unwrap();
    assert_eq!(result.values, ["((1 2) (3 4) (5 6))"]);
    assert!(result.output.is_empty());
}

#[test]
fn guard_normal_path_captures_cannot_corrupt_a_saved_caller() {
    let result = Vm::default()
        .eval(concat!(
            "(define saved #f) (define phase 0) (define results '()) ",
            "(let ((value (+ 10 (call/cc (lambda (k) (set! saved k) 1))))) ",
            "(do ((i 0 (+ i 1))) ((= i 100)) (guard (e (else 'caught)) (+ i 1))) ",
            "(set! results (cons value results))) (set! phase (+ phase 1)) ",
            "(cond ((= phase 1) (saved 2)) ((= phase 2) (saved 3))) (reverse results)",
        ))
        .unwrap();
    assert_eq!(result.values, ["(11 12 13)"]);
    assert!(result.output.is_empty());
}
