use parrot_scheme_rust::{LibrarySet, Limits, Vm};

fn machine(separator: &str) -> Vm {
    Vm::with_host_line_separator(Limits::default(), LibrarySet::default(), None, separator).unwrap()
}

#[test]
fn native_line_separator_is_per_vm_and_inherited_by_transformers() {
    let program = "(import (rnrs) (for (rnrs) expand))
                   (define-syntax expand-eol
                     (lambda (stx)
                       (datum->syntax #'expand-eol (symbol->string (native-eol-style)))))
                   (list (expand-eol) (transcoder-eol-style (native-transcoder))
                         (transcoder-eol-style (make-transcoder (utf-8-codec))))";
    let mut crlf = machine("\r\n");
    let mut nel = machine("\u{85}");
    assert_eq!(crlf.eval(program).unwrap().values, ["(\"crlf\" crlf crlf)"]);
    assert_eq!(nel.eval(program).unwrap().values, ["(\"nel\" nel nel)"]);
    assert_eq!(crlf.eval("(native-eol-style)").unwrap().values, ["crlf"]);
    let expression = "(import (rnrs) (rnrs eval))
                      (eval '(list (native-eol-style) (transcoder-eol-style (native-transcoder)))
                            (environment '(rnrs)))";
    assert_eq!(nel.eval(expression).unwrap().values, ["(nel nel)"]);
}
