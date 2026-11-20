use parrot_scheme_rust::{Datum, ErrorKind, Limits, Number, RunState, Vm, read};

fn result(source: &str) -> Vec<String> {
    Vm::default().eval(source).unwrap().values
}
fn check(source: &str, expected: &str) {
    assert_eq!(result(source), vec![expected], "{source}");
}
fn error(source: &str, kind: ErrorKind) {
    assert_eq!(
        Vm::default().eval(source).unwrap_err().kind,
        kind,
        "{source}"
    );
}

#[test]
fn exact_numbers() {
    for (s, v) in [
        ("(+ 9223372036854775807 1)", "9223372036854775808"),
        ("(/ 2 3)", "2/3"),
        ("(+ 1/3 1/6)", "1/2"),
        ("#e1.25", "5/4"),
        ("#xfeed", "65261"),
        ("#i3", "3.0"),
        ("(- 4)", "-4"),
        ("(/ 4)", "1/4"),
        ("(modulo -13 4)", "3"),
    ] {
        check(s, v);
    }
}
#[test]
fn truth_and_short_circuit() {
    for (s, v) in [
        ("(if '() 1 unbound)", "1"),
        ("(and #t 3)", "3"),
        ("(and #f missing)", "#f"),
        ("(or #f 7 missing)", "7"),
        ("(or)", "#f"),
        ("(and)", "#t"),
    ] {
        check(s, v);
    }
}
#[test]
fn closure_and_mutation() {
    check(
        "(define (counter n) (lambda () (set! n (+ n 1)) n)) (define next (counter 40)) (next) (next)",
        "42",
    );
}
#[test]
fn lexical_binding() {
    check("(let ((if +)) (if 1 2))", "3");
    check("(let ((x 7)) (let ((x 2) (y x)) (+ x y)))", "9");
    check("(let* ((x 2) (x (+ x 3))) x)", "5");
}
#[test]
fn recursive_binding() {
    check(
        "(letrec ((even (lambda (n) (if (= n 0) #t (odd (- n 1))))) (odd (lambda (n) (if (= n 0) #f (even (- n 1)))))) (even 1000))",
        "#t",
    );
    check("(letrec* ((x 3) (y (+ x 1))) y)", "4");
}
#[test]
fn uninitialized() {
    for s in [
        "(letrec* ((x y) (y 3)) x)",
        "(letrec ((x 1) (y x)) y)",
        "(letrec* ((x (begin (set! y 2) 1)) (y 3)) x)",
    ] {
        error(s, ErrorKind::Uninitialized);
    }
}
#[test]
fn internal_definition_cells() {
    check("((lambda () (define (f) x) (define x 42) (f)))", "42");
    error("((lambda () 1 (define x 2) x))", ErrorKind::Compile);
}
#[test]
fn named_let() {
    check(
        "(let ((loop 8)) (let loop ((n loop)) (if (= n 0) 42 (loop (- n 1)))))",
        "42",
    );
}
#[test]
fn rest_arguments() {
    check("((lambda (x . y) y) 1 2 3)", "(2 3)");
    check("((lambda xs xs) 1 2)", "(1 2)");
}
#[test]
fn apply_and_values() {
    check("(apply + 1 2 '(3 4))", "10");
    check("(call-with-values (lambda () (values 1 2)) +)", "3");
    assert_eq!(result("(values 1 2)"), vec!["1", "2"]);
    assert!(result("(values)").is_empty());
    error("(+ (values 1 2) 3)", ErrorKind::Values);
}
#[test]
fn continuation_escape() {
    check("(+ 1 (call/cc (lambda (k) (+ 2 (k 41)))))", "42");
    check(
        "(call-with-values (lambda () (call/cc (lambda (k) (k 1 2)))) +)",
        "3",
    );
}
#[test]
fn continuation_multishot() {
    let mut vm = Vm::default();
    assert_eq!(
        vm.eval("(define k #f) (+ 10 (call/cc (lambda (c) (set! k c) 1)))")
            .unwrap()
            .values,
        vec!["11"]
    );
    vm.collect_garbage();
    assert_eq!(vm.eval("(k 2)").unwrap().values, vec!["12"]);
    assert_eq!(vm.eval("(k 3)").unwrap().values, vec!["13"]);
}
#[test]
fn alias_and_cycles() {
    check(
        "(let* ((p (cons 1 2)) (q p)) (set-car! q 42) (car p))",
        "42",
    );
    check("(let ((p (cons 1 '()))) (set-cdr! p p) (list? p))", "#f");
    check(
        "(let ((p (cons 1 '())) (q (cons 1 '()))) (set-cdr! p p) (set-cdr! q q) (equal? p q))",
        "#t",
    );
}
#[test]
fn literal_immutability() {
    for s in [
        "(set-car! '(1 2) 3)",
        "(vector-set! '#(1) 0 3)",
        "(string-set! \"abc\" 0 #\\x)",
        "(bytevector-u8-set! #vu8(1) 0 3)",
    ] {
        error(s, ErrorKind::Assertion);
    }
}
#[test]
fn unicode_sequences() {
    check("(string-length \"你😀\")", "2");
    check("(char->integer (string-ref \"你😀\" 1))", "128512");
    check(
        "(let ((s (string-copy \"ab\"))) (string-set! s 1 #\\x) s)",
        "\"ax\"",
    );
}
#[test]
fn bytes_and_vectors() {
    check(
        "(let ((b (make-bytevector 3 -1))) (bytevector-u8-set! b 1 42) (bytevector->u8-list b))",
        "(255 42 255)",
    );
    check("(vector->list (list->vector '(1 2 3)))", "(1 2 3)");
}
#[test]
fn bounded_tail_calls_and_gc() {
    let mut vm = Vm::new(Limits {
        heap_objects: 512,
        gc_interval: 32,
        ..Limits::default()
    })
    .unwrap();
    let r = vm
        .eval("(define (sum n a) (if (= n 0) a (sum (- n 1) (+ a n)))) (sum 100000 0)")
        .unwrap();
    assert_eq!(r.values, vec!["5000050000"]);
    assert!(r.statistics.max_frames <= 3);
    assert!(r.statistics.collections > 100);
    assert!(r.statistics.heap_objects < 512);
}
#[test]
fn tail_apply() {
    let r = Vm::default()
        .eval("(define (loop n) (if (= n 0) 42 (apply loop (list (- n 1))))) (loop 10000)")
        .unwrap();
    assert_eq!(r.values, vec!["42"]);
    assert!(r.statistics.max_frames <= 3);
}
#[test]
fn slicing_and_cancel() {
    let mut vm = Vm::default();
    vm.start("(let loop () (loop))").unwrap();
    for _ in 0..10 {
        assert!(matches!(vm.run_slice(100).unwrap(), RunState::Yielded));
    }
    vm.cancel();
    assert_eq!(vm.run_slice(100).unwrap_err().kind, ErrorKind::Cancelled);
    assert_eq!(vm.eval("42").unwrap().values, vec!["42"]);
}
#[test]
fn fuel_and_output_limits() {
    let mut vm = Vm::new(Limits {
        instructions: 100,
        ..Limits::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval("(let loop () (loop))").unwrap_err().kind,
        ErrorKind::Resource
    );
    let mut vm = Vm::new(Limits {
        output_bytes: 3,
        ..Limits::default()
    })
    .unwrap();
    assert_eq!(
        vm.eval("(display \"abcd\")").unwrap_err().kind,
        ErrorKind::Resource
    );
}
#[test]
fn host_capability() {
    fn assert_send<T: Send>() {}
    assert_send::<Vm>();
    let mut vm = Vm::default();
    vm.register("host-add", |args| {
        let mut n = Number::integer(0).as_integer()?;
        for a in args {
            if let Datum::Number(v) = a {
                n += v.as_integer()?;
            }
        }
        Ok(Datum::Number(Number::Exact(n.into())))
    })
    .unwrap();
    assert_eq!(vm.eval("(host-add 20 22)").unwrap().values, vec!["42"]);
    error("(host-add)", ErrorKind::Unbound);
}
#[test]
fn output_and_exit() {
    let r = Vm::default()
        .eval("(display \"Hello World\\n\") (display (+ 40 2)) (newline) (exit)")
        .unwrap();
    assert_eq!(r.output, "Hello World\n42\n");
    assert_eq!(r.exit_status, Some(0));
    assert!(r.values.is_empty());
}
#[test]
fn reader_comments() {
    check("#| a #| b |# |# #; (ignored x) [ + 1 2]", "3");
    check("'a\\x20;b", "\\x61;\\x20;\\x62;");
    check("'(#t . #f)", "(#t . #f)");
}
#[test]
fn malformed_reader() {
    for s in [
        "(a]",
        "(a . b c)",
        "#vu8(256)",
        "\"\\xD800;\"",
        "#\\x110000",
        "#e1/0",
    ] {
        assert!(read(s, &Limits::default()).is_err(), "{s}");
    }
}
#[test]
fn retained_code_and_globals() {
    let mut vm = Vm::default();
    vm.eval("(define (f x) (+ x 1))").unwrap();
    for _ in 0..20 {
        vm.collect_garbage();
        assert_eq!(vm.eval("(f 41)").unwrap().values, vec!["42"]);
    }
}

#[test]
fn standard_control() {
    check(
        "(cond (#f 0) ((+ 1 2) => (lambda (x) (+ x 39))) (else 0))",
        "42",
    );
    check("(case 2 ((1 3) 0) ((2 4) 42))", "42");
    check(
        "(let ((f (case-lambda (() 0) ((x . y) (+ x (length y)))))) (f 40 1 2))",
        "42",
    );
    check(
        "(let ((x 7)) (let-values (((x y) (values 1 2)) ((z) (values x))) (+ x y z)))",
        "10",
    );
    check(
        "(let*-values (((x y) (values 1 2)) ((z) (values (+ x y)))) (+ x y z))",
        "6",
    );
    check(
        "(let-values (((x . y) (values 1 2 3))) (cons x y))",
        "(1 2 3)",
    );
    error("(let-values (((x y) (values 1))) x)", ErrorKind::Arity);
}

#[test]
fn core_binding_identity() {
    check("((lambda (begin) (begin 20 22)) +)", "42");
    check("(let ((lambda +)) (let ((x 42)) x))", "42");
    check("(let ((\\x0;lambda 7)) \\x0;lambda)", "7");
    error("((lambda (x) (define x 42) x) 3)", ErrorKind::Compile);
    check("(= 9007199254740993 9007199254740992.0)", "#f");
    check("(< 9007199254740992.0 9007199254740993)", "#t");
}

#[test]
fn deep_values_receiver_chain_is_trampolined() {
    let mut vm = Vm::new(Limits {
        heap_objects: 512,
        gc_interval: 16,
        ..Limits::default()
    })
    .unwrap();
    let result=vm.eval("(define (loop n) (if (= n 0) 42 (call-with-values (lambda () (loop (- n 1))) values))) (loop 2000)").unwrap();
    assert_eq!(result.values, vec!["42"]);
    assert!(result.statistics.max_frames >= 2000);
}
