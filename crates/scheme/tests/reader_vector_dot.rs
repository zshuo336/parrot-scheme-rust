use parrot_scheme_rust::{DatumReader, ErrorKind, Limits, Vm};

fn port(source: &str, custom: bool) -> String {
    let string_port = format!("(open-string-input-port \"{source}\")");
    if !custom {
        return string_port;
    }
    format!(
        "(let ((source {string_port})) (make-custom-textual-input-port \"grammar\" (lambda (b s n) (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f))"
    )
}

#[test]
fn reject_explicit_vector_dots_across_reader_and_ports() {
    let mut vm = Vm::default();
    for source in [
        "#(a . (b))",
        "#(a . ())",
        "#(a . [b])",
        "#vu8(1 . (2))",
        "#vu8(1 . ())",
        "#vu8(1 . [2])",
    ] {
        let error = DatumReader::new("grammar.ss", source, Limits::default())
            .unwrap()
            .read_all()
            .unwrap_err();
        assert_eq!(error.kind, ErrorKind::Reader, "{source}");
        assert_eq!(
            vm.inspect_input("input.ss", source).unwrap_err().kind,
            ErrorKind::Reader
        );
        for custom in [false, true] {
            let p = port(source, custom);
            let code = format!(
                "(import (rnrs) (rnrs io simple)) (let ((p {p})) (guard (c ((lexical-violation? c) (and (i/o-read-error? c) (eq? p (i/o-error-port c))))) (read p) #f))"
            );
            assert_eq!(
                vm.eval(&code).unwrap().values,
                ["#t"],
                "{source}, custom={custom}"
            );
        }
    }
}

#[test]
fn preserve_dots_in_nested_lists_and_numeric_tokens() {
    let mut vm = Vm::default();
    for (source, expected) in [
        ("#((a . b) (x . [y]) .5 ...)", "#((a . b) (x y) 0.5 ...)"),
        ("#vu8(#x1 #e2.0)", "#vu8(1 2)"),
    ] {
        let read = |s: &str| {
            DatumReader::new("grammar.ss", s, Limits::default())
                .unwrap()
                .read_next()
                .unwrap()
                .unwrap()
                .value
        };
        let datum = vm.import_value(&read(source), true).unwrap();
        assert_eq!(vm.write_value(&datum).unwrap(), expected);
        for custom in [false, true] {
            let code = format!(
                "(import (rnrs) (rnrs io simple)) (read {})",
                port(source, custom)
            );
            assert_eq!(vm.eval(&code).unwrap().values, [expected]);
        }
    }
}

#[test]
fn callback_port_preserves_dot_for_error_recovery() {
    let mut vm = Vm::default();
    for source in ["#(a . (b))", "#vu8(1 . (2))", "#(a ."] {
        let p = port(source, true);
        let code = format!(
            "(import (rnrs) (rnrs io simple)) (let ((p {p})) (guard (c ((lexical-violation? c) (eqv? (get-char p) #\\.))) (read p)))"
        );
        assert_eq!(vm.eval(&code).unwrap().values, ["#t"], "{source}");
    }
}
