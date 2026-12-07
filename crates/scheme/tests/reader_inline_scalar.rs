use parrot_scheme_rust::{DatumReader, ErrorKind, InputStatus, Limits, Vm};

fn quoted(source: &str) -> String {
    format!("\"{}\"", source.replace('\\', "\\\\").replace('"', "\\\""))
}

#[test]
fn hex_escapes_distinguish_irrecoverable_input_from_extendible_prefixes() {
    let mut vm = Vm::default();
    for prefix in ["\"\\x", "\\x", "name\\x"] {
        for (suffix, incomplete) in [
            ("G", false),
            ("４", false),
            ("F\n", false),
            ("110000", false),
            (";", false),
            ("D800;", false),
            ("", true),
            ("0", true),
            ("D800", true),
            ("10ffff", true),
        ] {
            let source = format!("{prefix}{suffix}");
            let error = DatumReader::new("hex.ss", &source, Limits::default())
                .unwrap()
                .read_all()
                .unwrap_err();
            assert_eq!(error.kind, ErrorKind::Reader, "{source:?}");
            assert_eq!(error.incomplete, incomplete, "{source:?}");
            let status = vm.inspect_input("hex.ss", &source);
            if incomplete {
                assert_eq!(status.unwrap(), InputStatus::Incomplete, "{source:?}");
            } else {
                assert_eq!(status.unwrap_err().kind, ErrorKind::Reader, "{source:?}");
            }
        }
    }
    for custom in [false, true] {
        for (source, expression) in [
            ("\"\\x000D8000;\"", "(string=? datum (string scalar))"),
            (
                "\\x000D8000;",
                "(string=? (symbol->string datum) (string scalar))",
            ),
            ("#\\x000D8000", "(char=? datum scalar)"),
        ] {
            let mut port = format!("(open-string-input-port {})", quoted(source));
            if custom {
                port = format!(
                    "(let ((s {port})) (make-custom-textual-input-port \"hex\" (lambda (b i n) (let ((k (get-string-n! s b i n))) (if (eof-object? k) 0 k))) #f #f #f))"
                );
            }
            let program = format!(
                "(import (rnrs) (rnrs io simple)) (let ((datum (read {port})) (scalar (integer->char #xd8000))) {expression})"
            );
            assert_eq!(
                vm.eval(&program).unwrap().values,
                ["#t"],
                "{source}, {custom}"
            );
        }
    }
}

#[test]
fn malformed_inline_scalars_do_not_request_another_character_from_the_port() {
    let mut vm = Vm::default();
    for prefix in ["\"\\x", "\\x"] {
        for suffix in ["４", "G", "110000", ";", "D800;"] {
            let source = format!("{prefix}{suffix}");
            let program = format!(
                "(import (rnrs) (rnrs mutable-strings)) (let* ((s (open-string-input-port {}))
                  (p (make-custom-textual-input-port \"one-char\" (lambda (buf start count)
                    (let ((ch (get-char s))) (when (eof-object? ch) (error 'port \"unexpected read\"))
                    (string-set! buf start ch) 1)) #f #f #f)))
                  (guard (c ((lexical-violation? c) (and (i/o-read-error? c) (eq? p (i/o-error-port c)))))
                    (read p) #f))", quoted(&source));
            assert_eq!(vm.eval(&program).unwrap().values, ["#t"], "{source:?}");
        }
    }
}
