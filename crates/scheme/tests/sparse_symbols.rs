use parrot_scheme_rust::{Datum, ErrorKind, Limits, Vm, read};

#[test]
fn symbols_with_sparse_escapes_round_trip_at_the_reader_token_limit() {
    let name = format!("->{} 😀", "a".repeat(65527));
    let mut vm = Vm::default();
    let datum = Datum::symbol(&name);
    let root = vm.import_value(&datum, false).unwrap();
    let spelling = vm.write_value(&root).unwrap();
    assert_eq!(spelling, datum.write());
    assert_eq!(spelling.encode_utf16().count(), 65536);
    assert_eq!(read(&spelling, &Limits::default()).unwrap(), [datum]);
    assert_eq!(
        read(&(spelling + "a"), &Limits::default())
            .unwrap_err()
            .kind,
        ErrorKind::Restriction
    );
}

#[test]
fn port_writers_and_readers_preserve_long_symbols_with_mixed_characters() {
    for (write, input, read_op) in [
        ("put-datum p sym", "raw", "get-datum"),
        (
            "write sym p",
            "(make-custom-textual-input-port \"chunk\" (lambda (buf i n) (let ((k (get-string-n! raw buf i (min n 64)))) (if (eof-object? k) 0 k))) #f #f #f)",
            "read",
        ),
    ] {
        let mut vm = Vm::default();
        let source = format!(
            r#"(import (rnrs) (rnrs io simple))
          (define sym (string->symbol (string-append "1" (make-string 14000 #\a) " b")))
          (let* ((text (call-with-string-output-port (lambda (p) ({write}))))
                 (raw (open-string-input-port (string-append text " 42"))) (p {input}))
            (and (eq? sym ({read_op} p)) (= 42 (read p)) (eof-object? (read p))))"#
        );
        assert_eq!(vm.eval(&source).unwrap().values, ["#t"]);
    }
}
