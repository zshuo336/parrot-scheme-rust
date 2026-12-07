use parrot_scheme_rust::Vm;

fn temporary_input(events: &str, body: &str) -> Vec<String> {
    let source = format!(
        r#"(import (rnrs) (rnrs eval))
        (define (make-segments . events)
          (make-custom-binary-input-port "segments"
            (lambda (bv start count)
              (if (null? events) 0
                  (let ((v (car events)))
                    (set! events (cdr events))
                    (if v (begin (bytevector-u8-set! bv start v) 1) 0)))) #f #f #f))
        (define p (transcoded-port (make-segments {events}) (native-transcoder)))
        {body}"#
    );
    Vm::default().eval(&source).unwrap().values
}

#[test]
fn temporary_eof_separates_transcoded_bulk_reads() {
    assert_eq!(
        temporary_input(
            "65 #f 66 #f 67",
            "(let* ((a (get-string-all p)) (b (get-string-all p))
        (c (get-string-all p)) (end (get-string-all p))) (list a b c (eof-object? end)))"
        ),
        [r#"("A" "B" "C" #t)"#]
    );
}

#[test]
fn temporary_eof_survives_repeated_lookahead_until_get() {
    assert_eq!(
        temporary_input(
            "65 #f 66 #f 67",
            "(let* ((a (get-char p)) (x (lookahead-char p))
        (y (port-eof? p)) (z (get-char p)) (b (get-char p)))
        (list (char->integer a) (eof-object? x) y (eof-object? z) (char->integer b)))"
        ),
        ["(65 #t #t #t 66)"]
    );
}

#[test]
fn temporary_eof_between_datums_is_consumed_once() {
    assert_eq!(temporary_input("40 49 41 #f 40 50 41 #f 40 51 41", "(let* ((a (get-datum p))
        (x (read p)) (b (read p)) (y (get-datum p)) (c (read p))) (list a (eof-object? x) b (eof-object? y) c))"),
        ["((1) #t (2) #t (3))"]);
}

#[test]
fn memory_port_capacity_keeps_successful_prefix_and_resets_after_extract() {
    let mut vm = Vm::default();
    for (open, buffer, write, small, length, last) in [
        (
            "(open-string-output-port)",
            "(make-string 524288 #\\a)",
            "put-string",
            "\"xy\"",
            "string-length",
            "(char->integer (string-ref data 1048575))",
        ),
        (
            "(open-bytevector-output-port)",
            "(make-bytevector 524288 7)",
            "put-bytevector",
            "#vu8(120 121)",
            "bytevector-length",
            "(bytevector-u8-ref data 1048575)",
        ),
        (
            "(open-bytevector-output-port (native-transcoder))",
            "(make-string 524288 #\\a)",
            "put-string",
            "\"xy\"",
            "bytevector-length",
            "(bytevector-u8-ref data 1048575)",
        ),
    ] {
        yes(
            &mut vm,
            &format!(
                "(let-values (((p get) {open})) (let ((b {buffer})) \
             ({write} p b) ({write} p b 0 524287) \
             (guard (c ((implementation-restriction-violation? c) \
               (let ((data (get))) (and (= ({length} data) 1048576) (= {last} 120) \
                 (= ({length} (get)) 0) \
                 (begin ({write} p {small} 0 1) (= ({length} (get)) 1)))))) \
               ({write} p {small}) #f)))"
            ),
        );
    }
}

#[test]
fn port_read_count_and_negative_position_have_separate_domains() {
    let mut vm = Vm::default();
    yes(
        &mut vm,
        "(let ((p (open-string-input-port \"x\"))) \
         (guard (c ((assertion-violation? c) (and (not (i/o-invalid-position-error? c)) (= (port-position p) 0)))) \
         (set-port-position! p -1) #f))",
    );
    for (kind, opener, expected) in [
        ("string", "(open-string-input-port \"x\")", "\"x\""),
        (
            "bytevector",
            "(open-bytevector-input-port #vu8(1))",
            "#vu8(1)",
        ),
    ] {
        yes(
            &mut vm,
            &format!("(equal? (get-{kind}-n {opener} 1048576) {expected})"),
        );
        for count in ["1048577", "18446744073709551616"] {
            yes(
                &mut vm,
                &format!(
                    "(let ((p {opener})) (and (equal? (get-{kind}-n p {count}) {expected}) \
                     (= (port-position p) 1) (eof-object? (get-{kind}-n p {count}))))"
                ),
            );
        }
    }
}

fn yes(vm: &mut Vm, expression: &str) {
    let source = format!("(import (rnrs) (rnrs eval)) {expression}");
    assert_eq!(vm.eval(&source).expect(&source).values, ["#t"]);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn public_port_call_shapes_and_constructor_domains_raise_assertions() {
    let mut vm = Vm::default();
    for name in [
        "eof-object",
        "standard-input-port",
        "standard-output-port",
        "standard-error-port",
        "current-input-port",
        "current-output-port",
        "current-error-port",
        "open-string-output-port",
    ] {
        yes(
            &mut vm,
            &format!("(guard (c ((assertion-violation? c) #t) (else #f)) ({name} #f) #f)"),
        );
    }
    for name in [
        "eof-object?",
        "port?",
        "input-port?",
        "output-port?",
        "textual-port?",
        "binary-port?",
        "buffer-mode?",
        "port-transcoder",
        "port-has-port-position?",
        "port-has-set-port-position!?",
        "port-position",
        "close-port",
        "close-input-port",
        "close-output-port",
        "port-eof?",
        "flush-output-port",
        "output-port-buffer-mode",
        "open-string-input-port",
    ] {
        for arguments in ["", "#f #f"] {
            yes(
                &mut vm,
                &format!(
                    "(guard (c ((assertion-violation? c) #t) (else #f)) ({name} {arguments}) #f)"
                ),
            );
        }
    }
    for expression in [
        "(open-string-input-port #f)",
        "(open-bytevector-input-port #f)",
        "(open-bytevector-input-port)",
        "(open-bytevector-input-port #vu8() #f #f)",
        "(open-bytevector-input-port #vu8() #t)",
        "(open-bytevector-input-port #vu8() (utf-8-codec))",
        "(open-bytevector-output-port #t)",
        "(open-bytevector-output-port (utf-8-codec))",
        "(open-bytevector-output-port #f #f)",
        "(call-with-bytevector-output-port values #t)",
        "(call-with-bytevector-output-port values #f #f)",
        "(call-with-bytevector-output-port #f)",
        "(call-with-string-output-port #f)",
        "(call-with-port (open-string-input-port \"\") #f)",
        "(transcoded-port (open-string-input-port \"\") (native-transcoder))",
        "(transcoded-port (open-bytevector-input-port #vu8()) #f)",
    ] {
        yes(
            &mut vm,
            &format!("(guard (c ((assertion-violation? c) #t) (else #f)) {expression} #f)"),
        );
    }
}

#[test]
fn output_helpers_preserve_defaults_result_types_and_ignore_callback_values() {
    let mut vm = Vm::default();
    for expression in [
        "(equal? (call-with-bytevector-output-port (lambda (p) (put-u8 p 7) (put-bytevector p #vu8(8 9)) (values))) #vu8(7 8 9))",
        "(equal? (call-with-bytevector-output-port (lambda (p) (put-u8 p 10) (values 1 2)) #f) #vu8(10))",
        "(equal? (call-with-bytevector-output-port (lambda (p) (put-string p \"A\") (values 1 2)) (native-transcoder)) #vu8(65))",
        "(string=? (call-with-string-output-port (lambda (p) (put-char p #\\x1f600) (values))) (string #\\x1f600))",
        "(let ((calls 0)) (let ((result (call-with-string-output-port (lambda (p) (set! calls (+ calls 1)) (put-string p \"ok\") (values 1 2 3))))) (and (= calls 1) (string=? result \"ok\"))))",
        "(let ((a (open-bytevector-input-port #vu8() #f)) (b (open-bytevector-input-port #vu8(65) (native-transcoder)))) (and (binary-port? a) (not (port-transcoder a)) (textual-port? b) (char=? (get-char b) #\\A)))",
    ] {
        yes(&mut vm, expression);
    }
}

#[test]
fn port_enumeration_syntax_checks_unused_forms_and_renamed_bindings() {
    let mut vm = Vm::default();
    for form in [
        "(buffer-mode)",
        "(buffer-mode none line)",
        "(buffer-mode wrong)",
        "(buffer-mode \"none\")",
        "(buffer-mode . none)",
        "(file-options wrong)",
        "(file-options \"no-fail\")",
        "(file-options . no-fail)",
        "(if #f (buffer-mode wrong) 42)",
        "(lambda () (file-options wrong))",
    ] {
        yes(
            &mut vm,
            &format!(
                "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '{form} (environment '(rnrs))) #f)"
            ),
        );
    }
    yes(
        &mut vm,
        "(let ((e (environment '(rnrs base) '(rename (rnrs io ports) (buffer-mode mode) (file-options options)) '(rnrs enums)))) (eval '(and (eq? (mode line) 'line) (equal? (enum-set->list (options no-fail no-fail)) '(no-fail))) e))",
    );
}
