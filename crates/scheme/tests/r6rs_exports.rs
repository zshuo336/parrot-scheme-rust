use parrot_scheme_rust::Vm;
use std::collections::BTreeMap;

// 按 JVM 的 verify_r6rs_exports.py 分组。导出名称与类别来自 Chez 的版本 6 环境。
#[test]
fn all_r6rs_exports_keep_identity_and_procedure_bindings_across_phases() {
    let mut libraries = BTreeMap::<_, BTreeMap<_, _>>::new();
    for line in include_str!("fixtures/chez-r6rs-exports.tsv").lines() {
        let mut fields = line.split('\t');
        let library = fields.next().unwrap();
        let name = fields.next().unwrap();
        let procedure = match fields.next() {
            Some("values") => true,
            Some("syntax") => false,
            kind => panic!("unexpected export kind {kind:?}"),
        };
        assert!(fields.next().is_none());
        assert!(
            libraries
                .entry(library)
                .or_default()
                .insert(name, procedure)
                .is_none()
        );
    }
    assert_eq!(libraries.len(), 26);
    let mut programs = 0;
    let mut bindings = 0;
    let mut procedures = 0;
    for (library, names) in libraries {
        let versioned = format!("{} (6))", library.strip_suffix(')').unwrap());
        let names: Vec<_> = names.into_iter().collect();
        for chunk in names.chunks(40) {
            let mut identities = Vec::new();
            let mut predicates = Vec::new();
            for &(name, procedure) in chunk {
                identities.push(format!("(same-binding a:{name} b:{name})"));
                if procedure {
                    predicates.push(format!("(procedure? a:{name})"));
                }
            }
            let values = predicates.len();
            let identities = identities.join(" ");
            let predicates = predicates.join(" ");
            let program = format!(
                r#"#!r6rs
(import (rnrs) (rnrs eval) (for (rnrs) expand)
        (for (prefix {versioned} a:) run expand) (prefix {versioned} b:))
(define-syntax same-binding
  (lambda (stx)
    (syntax-case stx ()
      ((_ a b) (if (free-identifier=? #'a #'b) #'#t #'#f)))))
(define-syntax expand-values
  (lambda (stx) (datum->syntax #'expand-values (list 'quote (list {predicates})))))
(write (list {identities})) (newline)
(write (list {predicates})) (newline)
(write (expand-values)) (newline)
(write (eval '(list {predicates}) (environment '(rnrs) '(prefix {versioned} a:)))) (newline)
"#
            );
            let mut expected = String::new();
            for count in [chunk.len(), values, values, values] {
                expected.push_str(&format!("({})\n", vec!["#t"; count].join(" ")));
            }
            let result = Vm::default()
                .eval(&program)
                .unwrap_or_else(|error| panic!("{library} {}: {error}", chunk[0].0));
            assert_eq!(result.output, expected, "{library} {}", chunk[0].0);
            programs += 1;
            bindings += chunk.len();
            procedures += values;
        }
    }
    assert_eq!((programs, bindings, procedures), (54, 1466, 1267));
}
