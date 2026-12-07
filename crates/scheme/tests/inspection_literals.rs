use parrot_scheme_rust::{Cancellation, CompilationInspector, Limits};

#[test]
fn expansion_literals_keep_readable_string_escapes_in_both_directions() {
    let literal = r#""a\"b\\c\nd\re\tf\x0;\x2028;""#;
    let source = format!(
        "(import (rnrs)) (define-syntax keep (syntax-rules () ((_ x) (quote x)))) (keep {literal})"
    );
    let inspection = CompilationInspector::inspect(
        "literal.ss",
        &source,
        &Default::default(),
        Limits::default(),
        Cancellation::default(),
    )
    .unwrap();
    let [step] = inspection.steps() else {
        panic!("expected one expansion")
    };
    for (text, head) in [(&step.input, "keep"), (&step.output, "quote")] {
        assert_eq!(text, &format!("({head} {literal})"));
        let forms = parrot_scheme_rust::read(text, &Limits::default()).unwrap();
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].write(), *text);
    }
}
