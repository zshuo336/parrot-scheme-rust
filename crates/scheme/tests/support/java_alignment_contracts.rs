use parrot_scheme_rust::Vm;

fn eval(source: &str) -> String {
    Vm::default()
        .eval(&format!("(import (rnrs) (rnrs eval)) {source}"))
        .expect(source)
        .values
        .pop()
        .unwrap()
}

#[test]
fn mixed_context_mutable_record_names_follow_type_not_field() {
    let field_pattern = "((_ field) (let () (define-record-type t (fields (mutable field))) (define r (make-t 1)) (t-x-set! r 42) (t-x r)))";
    let type_pattern = "((_ type maker getter setter) (let () (define-record-type type (fields (mutable x))) (define r (maker 1)) (setter r 42) (getter r)))";
    for derived in [false, true] {
        for (pattern, invocation) in [
            (field_pattern, "(build x)"),
            (type_pattern, "(build t make-t t-x t-x-set!)"),
        ] {
            let transformer = if derived {
                format!(
                    "(lambda (stx) (syntax-case stx () {}))",
                    pattern.replace(" (let ()", " #'(let ()")
                )
            } else {
                format!("(syntax-rules () {pattern})")
            };
            assert_eq!(
                eval(&format!(
                    "(let ((t-x-set! 0)) (define-syntax build {transformer}) {invocation})"
                )),
                "42"
            );
        }
    }
}
#[test]
fn inherited_field_offsets_match_independent_layout_oracle() {
    for width in 0..=3 {
        for depth in 1..=4 {
            let mut source = String::new();
            for level in 0..depth {
                let parent = if level == 0 {
                    "#f".into()
                } else {
                    format!("t{}", level - 1)
                };
                source.push_str(&format!("(define t{level} (make-record-type-descriptor 't{level} {parent} #f #f #f '#({}))) ", "(mutable same)".repeat(width)));
            }
            source.push_str(&format!(
                "(define r ((record-constructor (make-record-constructor-descriptor t{} #f #f))",
                depth - 1
            ));
            for i in 0..width * depth {
                source.push_str(&format!(" {i}"));
            }
            source.push_str(")) ");
            let mut expected = Vec::new();
            let mut accessors = Vec::new();
            for level in 0..depth {
                for field in 0..width {
                    let value = 100 + level * width + field;
                    source.push_str(&format!("((record-mutator t{level} {field}) r {value}) "));
                    accessors.push(format!("((record-accessor t{level} {field}) r)"));
                    expected.push(value.to_string());
                }
            }
            source.push_str(&format!("(list {})", accessors.join(" ")));
            assert_eq!(
                eval(&source),
                format!("({})", expected.join(" ")),
                "width={width};depth={depth}"
            );
        }
    }
}
#[test]
fn nongenerative_record_checks_declared_opacity_under_opaque_parent() {
    assert_eq!(
        eval(
            "(guard (c ((assertion-violation? c) #t) (else #f)) (define p (make-record-type-descriptor 'p #f #f #f #t '#())) (make-record-type-descriptor 't p 'same #f #f '#()) (make-record-type-descriptor 't p 'same #f #t '#()) #f)"
        ),
        "#t"
    );
}

#[test]
fn standard_condition_uid_returns_the_original_record_descriptor() {
    let program = r#"
        (define r (record-type-descriptor &message))
        (define (again fields)
          (make-record-type-descriptor 'alias (record-type-parent r) (record-type-uid r)
            (record-type-sealed? r) (record-type-opaque? r) fields))
        (list (guard (e ((assertion-violation? e) (condition-message e))) (again '#()) #f)
              (guard (e ((assertion-violation? e) (condition-message e))) (again '#((immutable other))) #f)
              (let ((a (again '#((immutable message)))))
                (and (eqv? r a)
                     ((record-predicate a) (make-message-condition "ok"))
                     (message-condition?
                       ((record-constructor (make-record-constructor-descriptor a #f #f)) "ok"))))
              (let ((a (make-record-type-descriptor 'ordinary #f 'parrot:r6rs:ordinary #f #f '#())))
                (eqv? a (make-record-type-descriptor 'alias #f 'parrot:r6rs:ordinary #f #f '#()))))
    "#;
    assert_eq!(
        eval(program),
        r#"("embedded.ss:4:11 [assertion] Incompatible nongenerative record declaration" "embedded.ss:4:11 [assertion] Incompatible nongenerative record fields" #t #t)"#
    );
}
#[test]
fn identifier_setters_accept_vector_dotted_and_nested_patterns_in_both_paths() {
    for derived in [false, true] {
        for (pattern, body, input, expected) in [
            (
                "#(x ... tail)",
                "(list 'target x ... tail)",
                "#(1 2 3)",
                "(items 1 2 3)",
            ),
            (
                "(first . rest)",
                "(list 'target first 'rest)",
                "(1 . tail)",
                "(items 1 tail)",
            ),
            (
                "((x ...) ...)",
                "(list 'target (list (list x ...) ...))",
                "((1 2) () (3))",
                "(items ((1 2) () (3)))",
            ),
        ] {
            let form = format!("(identifier-syntax (_ #f) ((set! target {pattern}) {body}))");
            let form = if derived {
                format!("(let () {form})")
            } else {
                form
            };
            assert_eq!(
                eval(&format!(
                    "(define-syntax items {form}) (set! items {input})"
                )),
                expected
            );
        }
    }
}
#[test]
fn identifier_setters_keep_multiple_values_and_constant_tail_depth() {
    for derived in [false, true] {
        let transform = |s: &str| {
            if derived {
                format!("(let () {s})")
            } else {
                s.into()
            }
        };
        assert_eq!(
            eval(&format!(
                "(define-syntax pair {}) (call-with-values (lambda () (set! pair (1 2))) list)",
                transform("(identifier-syntax (_ 0) ((set! target (a b)) (values a b)))")
            )),
            "(1 2)"
        );
        let source = format!(
            "(import (rnrs)) (define-syntax recur {}) (define (loop n) (if (= n 0) n (set! recur ((- n 1))))) (loop 10000)",
            transform("(identifier-syntax (_ 0) ((set! target (n)) (loop n)))")
        );
        let result = Vm::default().eval(&source).unwrap();
        assert_eq!(result.values, ["0"]);
        assert!(result.statistics.max_frames < 20);
    }
}
#[test]
fn quasisyntax_nested_double_splices_preserve_inner_marker_and_zero_operands() {
    for (body, expected) in [
        (
            "(list #'c #'d)",
            "(a (quasisyntax (b (unsyntax-splicing c d))))",
        ),
        ("'()", "(a (quasisyntax (b (unsyntax-splicing))))"),
    ] {
        assert_eq!(
            eval(&format!("(syntax->datum #`(a #`(b #,@#,@{body})))")),
            expected
        );
    }
}
