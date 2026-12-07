use parrot_scheme_rust::{ErrorKind, Vm};

#[test]
fn transcoder_encoded_limit_counts_bytes_after_encoding_and_recovers() {
    let mut vm = Vm::default();
    for (codec, eol, count, character, expected) in [
        ("utf-8-codec", "none", 349525, "#\\x4e2d", "1048575"),
        ("utf-8-codec", "none", 349526, "#\\x4e2d", "restriction"),
        ("utf-16-codec", "none", 524287, "#\\a", "1048576"),
        ("utf-16-codec", "none", 524288, "#\\a", "restriction"),
        ("utf-8-codec", "crlf", 524288, "#\\newline", "1048576"),
        ("utf-8-codec", "crlf", 524289, "#\\newline", "restriction"),
        ("latin-1-codec", "none", 1048575, "#\\a", "1048575"),
        ("utf-16-codec", "none", 0, "#\\a", "0"),
    ] {
        let source = format!(
            "(import (rnrs)) (guard (c ((implementation-restriction-violation? c) 'restriction)) \
             (bytevector-length (string->bytevector (make-string {count} {character}) \
             (make-transcoder ({codec}) (eol-style {eol})))))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, [expected]);
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    let source = "(import (rnrs)) (guard (c ((i/o-encoding-error? c) 'encoding)) \
        (string->bytevector (string-append (make-string 524289 #\\newline) \"\\x4e2d;\") \
        (make-transcoder (latin-1-codec) (eol-style crlf) (error-handling-mode raise))))";
    assert_eq!(vm.eval(source).unwrap().values, ["encoding"]);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn condition_parent_validation_precedes_record_creation_and_recovers() {
    let mut vm = Vm::default();
    for (clauses, column) in [
        ("(fields)", 134),
        ("(sealed #t) (fields)", 146),
        ("(opaque #t) (fields x)", 148),
        ("(fields x)", 136),
    ] {
        let source = format!(
            "(import (rnrs)) (guard (c (else (list (assertion-violation? c) (condition-message c)))) \
             (let () (define-record-type parent {clauses}) \
             (define-condition-type &child parent make-child child? (x child-x)) #f))"
        );
        let result = vm.eval(&source).unwrap();
        assert_eq!(
            result.values,
            [format!(
                "(#t \"embedded.ss:1:{column} [assertion] Expected condition record type descriptor\")"
            )]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    let source = "(import (rnrs)) (let () \
        (define-condition-type &parent &condition make-parent parent? (x parent-x)) \
        (define-condition-type &child &parent make-child child? (y child-y)) \
        (let ((c (make-child 41 42))) \
        (list (condition? c) (parent? c) (child? c) (parent-x c) (child-y c))))";
    assert_eq!(vm.eval(source).unwrap().values, ["(#t #t #t 41 42)"]);
}

#[test]
fn anonymous_record_identity_is_scoped_to_each_expansion_not_each_execution() {
    let mut vm = Vm::default();
    for (body, expected) in [
        (
            "(let () (define (shared) (define-record-type t (nongenerative) (fields x)) (record-type-descriptor t)) (eq? (shared) (shared)))",
            "#t",
        ),
        (
            "(let () (define (fresh) (define-record-type t (fields x)) (record-type-descriptor t)) (eq? (fresh) (fresh)))",
            "#f",
        ),
        (
            "(let* ((env (environment '(rnrs))) (source '(let () (define-record-type t (nongenerative) (fields x)) (record-type-descriptor t)))) (eq? (eval source env) (eval source env)))",
            "#f",
        ),
        (
            "(let* ((env (environment '(rnrs))) (a (eval '(let () (define-record-type t (nongenerative) (fields x)) (record-type-descriptor t)) env)) (b (eval '(let () (define-record-type t (nongenerative) (fields y)) (record-type-descriptor t)) env))) (list (eq? a b) (record-type-field-names a) (record-type-field-names b)))",
            "(#f #(x) #(y))",
        ),
        (
            "(let* ((env (environment '(rnrs))) (source '(let () (define-record-type t (nongenerative explicit-id) (fields x)) (record-type-descriptor t)))) (eq? (eval source env) (eval source env)))",
            "#t",
        ),
        (
            "(let () (define-syntax r (syntax-rules () ((_ name) (define-record-type name (nongenerative) (fields x))))) (r a) (r b) (eq? (record-type-descriptor a) (record-type-descriptor b)))",
            "#f",
        ),
    ] {
        let source = format!("(import (rnrs) (rnrs eval)) {body}");
        assert_eq!(vm.eval(&source).expect(&source).values, [expected]);
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[test]
fn record_constructor_checks_descriptor_domain_and_keeps_protocol_result_payload() {
    let mut vm = Vm::default();
    for value in [
        "#f",
        "#t",
        "0",
        "#\\a",
        "'x",
        "'()",
        "'#()",
        "\"x\"",
        "(make-record-type-descriptor 't #f #f #f #f '#())",
    ] {
        let source = format!("(import (rnrs)) (record-constructor {value})");
        assert_eq!(
            vm.eval(&source).expect_err(&source).kind,
            ErrorKind::Assertion,
            "{source}"
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    let make = "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) (record-constructor (make-record-constructor-descriptor t #f (lambda (n) #f))))";
    let source = format!(
        "(import (rnrs)) (guard (c (else (list (assertion-violation? c) (condition-who c) (condition-message c) (condition-irritants c)))) {make})"
    );
    assert_eq!(
        vm.eval(&source).unwrap().values,
        ["(#t record-constructor \"Protocol did not return a procedure\" (#f))"]
    );
    assert_eq!(
        vm.eval(&format!("(import (rnrs)) {make}"))
            .unwrap_err()
            .kind,
        ErrorKind::Uncaught
    );
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    let source = "(import (rnrs)) (let ((payload (vector 42))) (guard (c (else (eq? payload (car (condition-irritants c))))) (let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) (record-constructor (make-record-constructor-descriptor t #f (lambda (n) payload))))))";
    assert_eq!(vm.eval(source).unwrap().values, ["#t"]);
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
}

#[test]
fn record_error_domains_indexes_and_validation_order_match_reference() {
    let mut vm = Vm::default();
    for source in [
        "(record-rtd #f)",
        "(make-record-type-descriptor 't #f #f #f #f #f)",
        "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) (make-record-constructor-descriptor t #t #f))",
        "(let ((t (make-record-type-descriptor 't #f #f #f #f '#((mutable x))))) ((record-accessor t 0) #f))",
        "(let ((t (make-record-type-descriptor 't #f #f #f #f '#((mutable x))))) ((record-mutator t 0) #f 42))",
    ] {
        assert_eq!(
            vm.eval(&format!("(import (rnrs)) {source}"))
                .expect_err(source)
                .kind,
            ErrorKind::Assertion,
            "{source}"
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    for name in ["record-accessor", "record-mutator", "record-field-mutable?"] {
        for (index, kind) in [
            ("1", ErrorKind::Assertion),
            ("2", ErrorKind::Assertion),
            ("1048575", ErrorKind::Assertion),
            ("1048576", ErrorKind::Assertion),
            ("-1", ErrorKind::Range),
            ("0.0", ErrorKind::Type),
        ] {
            let source = format!(
                "(import (rnrs)) (let ((t (make-record-type-descriptor 't #f #f #f #f '#((mutable x))))) ({name} t {index}))"
            );
            assert_eq!(vm.eval(&source).expect_err(&source).kind, kind, "{source}");
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
    }
    for (source, message) in [
        (
            "(make-record-type-descriptor #f #f #f #f #f #f)",
            "embedded.ss:1:57 [assertion] Expected symbol",
        ),
        (
            "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) (make-record-constructor-descriptor t #t #t))",
            "embedded.ss:1:118 [type] Expected procedure",
        ),
    ] {
        let source = format!("(import (rnrs)) (guard (c (else (condition-message c))) {source})");
        assert_eq!(vm.eval(&source).unwrap().values, [format!("\"{message}\"")]);
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[test]
fn noncontinuable_return_conditions_keep_message_and_original_values() {
    let mut vm = Vm::default();
    for (returned, irritants) in [
        ("(values)", "()"),
        ("42", "(42)"),
        ("(values 1 2 3)", "(1 2 3)"),
    ] {
        let source = format!(
            "(import (rnrs)) (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (list (non-continuable-violation? c) (message-condition? c) (condition-message c) (irritants-condition? c) (condition-irritants c)))) (lambda () (with-exception-handler (lambda (c) {returned}) (lambda () (raise 'original)))))))"
        );
        assert_eq!(
            vm.eval(&source).unwrap().values,
            [format!(
                "(#t #t \"Non-continuable exception handler returned\" #t {irritants})"
            )]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    let source = "(import (rnrs)) (let ((payload (vector 'original))) (call/cc (lambda (escape) (with-exception-handler (lambda (c) (escape (eq? payload (car (condition-irritants c))))) (lambda () (with-exception-handler (lambda (c) payload) (lambda () (raise #f))))))))";
    assert_eq!(vm.eval(source).unwrap().values, ["#t"]);
}

#[test]
fn guard_rejects_malformed_binding_and_cond_clauses() {
    for form in [
        "(guard)",
        "(guard (c))",
        "(guard () 1)",
        "(guard (1 (else 1)) 2)",
        "(guard (c (else 1) (#t 2)) (raise 1))",
        "(guard (c (#t =>)) (raise 1))",
        "(guard (c (#t => values 42)) (raise 1))",
    ] {
        yes(&format!(
            "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '{form} (environment '(rnrs))) #f)"
        ));
    }
}

#[test]
fn condition_errors_keep_payload_codes_and_vm_recovery() {
    let mut vm = Vm::default();
    let caught = vm.eval("(import (rnrs)) (guard (c (else (list (assertion-violation? c) (who-condition? c) (if (who-condition? c) (condition-who c) #f) (condition-message c) (condition-irritants c)))) (condition-accessor (record-type-descriptor &message) #f))").unwrap();
    assert_eq!(
        caught.values,
        ["(#t #t condition-accessor \"Expected procedure\" (#f))"]
    );
    for (source, kind) in [
        (
            "(condition-accessor (record-type-descriptor &message) #f)",
            ErrorKind::Uncaught,
        ),
        ("(condition-predicate #f)", ErrorKind::Assertion),
        ("(condition-accessor #f #f)", ErrorKind::Assertion),
        ("(simple-conditions #f)", ErrorKind::Assertion),
        ("(condition #f)", ErrorKind::Assertion),
        ("(condition-message #f)", ErrorKind::Assertion),
        (
            "((condition-accessor (record-type-descriptor &message) values) #f)",
            ErrorKind::Assertion,
        ),
        ("(condition-predicate)", ErrorKind::Arity),
        ("(condition-accessor)", ErrorKind::Arity),
        (
            "((condition-predicate (record-type-descriptor &message)))",
            ErrorKind::Arity,
        ),
        (
            "((condition-accessor (record-type-descriptor &message) values))",
            ErrorKind::Arity,
        ),
    ] {
        let error = vm
            .eval(&format!("(import (rnrs)) {source}"))
            .expect_err(source);
        assert_eq!(error.kind, kind, "{source}");
        assert_eq!(vm.eval("(+ 20 22)").unwrap().values, ["42"], "{source}");
    }
}

#[test]
fn record_native_procedures_report_arity_before_argument_domains() {
    let mut vm = Vm::default();
    for (name, count) in [
        ("make-record-type-descriptor", 6usize),
        ("record-type-descriptor?", 1),
        ("make-record-constructor-descriptor", 3),
        ("record-predicate", 1),
        ("record-accessor", 2),
        ("record-mutator", 2),
        ("record?", 1),
        ("record-rtd", 1),
        ("record-type-name", 1),
        ("record-type-parent", 1),
        ("record-type-uid", 1),
        ("record-type-generative?", 1),
        ("record-type-sealed?", 1),
        ("record-type-opaque?", 1),
        ("record-type-field-names", 1),
        ("record-field-mutable?", 2),
    ] {
        for actual in [count - 1, count + 1] {
            let source = format!("(import (rnrs)) ({name}{})", " #f".repeat(actual));
            assert_eq!(
                vm.eval(&source).expect_err(&source).kind,
                ErrorKind::Arity,
                "{source}"
            );
            assert_eq!(vm.eval("42").unwrap().values, ["42"]);
        }
    }
}

fn yes(source: &str) {
    let result = Vm::default()
        .eval(&format!("(import (rnrs) (rnrs eval)) {source}"))
        .expect(source);
    assert_eq!(result.values, ["#t"], "{source}");
}
fn rejected(source: &str) {
    yes(&format!(
        "(guard (c ((assertion-violation? c) #t) (else #f)) {source} #f)"
    ));
}
fn arities(rows: &[(&str, usize)]) {
    for (name, count) in rows {
        rejected(&format!("({name}{})", " #f".repeat(count - 1)));
        rejected(&format!("({name}{})", " #f".repeat(count + 1)));
    }
}
#[test]
fn all_standard_condition_predicates_are_total_and_check_arity() {
    let names = "condition? message-condition? warning? serious-condition? error? violation? assertion-violation? irritants-condition? who-condition? non-continuable-violation? implementation-restriction-violation? lexical-violation? syntax-violation? undefined-violation? no-infinities-violation? no-nans-violation? i/o-error? i/o-read-error? i/o-write-error? i/o-invalid-position-error? i/o-filename-error? i/o-file-protection-error? i/o-file-is-read-only-error? i/o-file-already-exists-error? i/o-file-does-not-exist-error? i/o-port-error? i/o-decoding-error? i/o-encoding-error?";
    yes(&format!(
        "(for-all (lambda (p) (for-all (lambda (x) (eq? #f (p x))) (list #f #t '() 0 'x \"s\" '#() #vu8() values (current-output-port) (make-record-type-descriptor 't #f #f #f #f '#())))) (list {names}))"
    ));
    for name in names.split_whitespace() {
        arities(&[(name, 1)]);
    }
}
#[test]
fn standard_fields_select_first_subtype_and_retain_arbitrary_payloads() {
    for (constructor, accessor) in [
        ("make-message-condition p", "condition-message"),
        ("make-irritants-condition p", "condition-irritants"),
        ("make-who-condition p", "condition-who"),
        ("make-syntax-violation p #f", "syntax-violation-form"),
        ("make-syntax-violation #f p", "syntax-violation-subform"),
        ("make-i/o-invalid-position-error p", "i/o-error-position"),
        ("make-i/o-filename-error p", "i/o-error-filename"),
        ("make-i/o-file-protection-error p", "i/o-error-filename"),
        ("make-i/o-file-is-read-only-error p", "i/o-error-filename"),
        ("make-i/o-file-already-exists-error p", "i/o-error-filename"),
        ("make-i/o-file-does-not-exist-error p", "i/o-error-filename"),
        ("make-i/o-port-error p", "i/o-error-port"),
        ("make-i/o-decoding-error p", "i/o-error-port"),
        ("make-i/o-encoding-error p #f", "i/o-error-port"),
        ("make-i/o-encoding-error #f p", "i/o-encoding-error-char"),
    ] {
        yes(&format!(
            "(let* ((p (vector 'payload)) (a ({constructor})) (b ({}))) (eq? p ({accessor} (condition (make-warning) a b))))",
            constructor.replace(" p", " #f")
        ));
        for arguments in ["", " #f #f", " #f", " (condition)", " (make-warning)"] {
            rejected(&format!("({accessor}{arguments})"));
        }
    }
}
#[test]
fn compound_conditions_and_generated_operations_check_all_call_shapes() {
    arities(&[
        ("simple-conditions", 1),
        ("condition?", 1),
        ("condition-predicate", 1),
        ("condition-accessor", 2),
    ]);
    for source in [
        "(condition #f)",
        "(condition (make-warning) #f)",
        "(simple-conditions #f)",
        "(condition-predicate #f)",
        "(condition-accessor (record-type-descriptor &message) #f)",
        "(condition-accessor (make-record-type-descriptor 't #f #f #f #f '#()) values)",
        "((condition-predicate (record-type-descriptor &message)))",
        "((condition-predicate (record-type-descriptor &message)) #f #f)",
        "((condition-accessor (record-type-descriptor &message) condition-message))",
        "((condition-accessor (record-type-descriptor &message) condition-message) #f #f)",
    ] {
        rejected(source);
    }
    yes(
        "(let ((p (condition-predicate (record-type-descriptor &condition)))) (and (condition? (condition)) (not (p (condition))) (p (make-warning)) (not (p #f))))",
    );
}
#[test]
fn every_record_procedure_checks_arity_before_domain() {
    arities(&[
        ("make-record-type-descriptor", 6),
        ("record-type-descriptor?", 1),
        ("make-record-constructor-descriptor", 3),
        ("record-constructor", 1),
        ("record-predicate", 1),
        ("record-accessor", 2),
        ("record-mutator", 2),
        ("record?", 1),
        ("record-rtd", 1),
        ("record-type-name", 1),
        ("record-type-parent", 1),
        ("record-type-uid", 1),
        ("record-type-generative?", 1),
        ("record-type-sealed?", 1),
        ("record-type-opaque?", 1),
        ("record-type-field-names", 1),
        ("record-field-mutable?", 2),
    ]);
}
#[test]
fn exceptions_and_sorting_check_all_public_arities() {
    arities(&[
        ("with-exception-handler", 2),
        ("raise", 1),
        ("raise-continuable", 1),
        ("list-sort", 2),
        ("vector-sort", 2),
        ("vector-sort!", 2),
    ]);
    for name in ["error", "assertion-violation"] {
        rejected(&format!("({name})"));
        rejected(&format!("({name} #f)"));
    }
}
#[test]
fn record_auxiliaries_reject_independent_use_and_malformed_clauses() {
    let check = |form: &str| {
        yes(&format!(
            "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '{form} (environment '(rnrs))) #f)"
        ))
    };
    for name in [
        "fields",
        "mutable",
        "immutable",
        "parent",
        "protocol",
        "sealed",
        "opaque",
        "nongenerative",
        "parent-rtd",
    ] {
        check(name);
        check(&format!("({name})"));
    }
    for form in [
        "(define-record-type t (fields (mutable x get set extra)))",
        "(define-record-type t (fields (immutable x get extra)))",
        "(define-record-type t (fields x) (fields y))",
        "(define-record-type t (parent))",
        "(define-record-type t (protocol))",
        "(define-record-type t (sealed))",
        "(define-record-type t (opaque))",
        "(define-record-type t (nongenerative 1))",
        "(define-record-type t (parent-rtd #f))",
    ] {
        check(&format!("(let () {form} #t)"));
    }
}
