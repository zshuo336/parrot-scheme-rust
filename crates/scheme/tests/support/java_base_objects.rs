use parrot_scheme_rust::{Datum, Vm};

fn eval(source: &str) -> String {
    Vm::default()
        .eval(&format!(
            "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) {source}"
        ))
        .unwrap()
        .values[0]
        .clone()
}
fn rejected(source: &str) {
    assert_eq!(
        eval(&format!(
            "(guard (c ((assertion-violation? c) #t) (else #f)) {source} #f)"
        )),
        "#t",
        "{source}"
    );
}

#[test]
fn standard_predicates_distinguish_every_value_category_and_callable_form() {
    for (value, expected) in [
        ("#f", "(#t #t #f #f #f)"),
        ("#t", "(#f #t #f #f #f)"),
        ("0", "(#f #f #f #f #f)"),
        ("'()", "(#f #f #f #f #f)"),
        ("'x", "(#f #f #t #f #f)"),
        ("#\\a", "(#f #f #f #t #f)"),
        ("\"x\"", "(#f #f #f #f #f)"),
        ("'(1)", "(#f #f #f #f #f)"),
        ("'#()", "(#f #f #f #f #f)"),
        ("#vu8()", "(#f #f #f #f #f)"),
        ("values", "(#f #f #f #f #t)"),
        ("(lambda () 1)", "(#f #f #f #f #t)"),
        ("(case-lambda (() 1))", "(#f #f #f #f #t)"),
        ("(call/cc (lambda (k) k))", "(#f #f #f #f #t)"),
        (
            "(record-predicate (make-record-type-descriptor 't #f #f #f #f '#()))",
            "(#f #f #f #f #t)",
        ),
    ] {
        assert_eq!(
            eval(&format!(
                "(let ((v {value})) (list (not v) (boolean? v) (symbol? v) (char? v) (procedure? v)))"
            )),
            expected,
            "{value}"
        );
    }
}

#[test]
fn every_public_object_arity_is_checked() {
    for row in [
        "eq?:2:2",
        "eqv?:2:2",
        "equal?:2:2",
        "not:1:1",
        "boolean?:1:1",
        "boolean=?:2:9",
        "pair?:1:1",
        "cons:2:2",
        "car:1:1",
        "cdr:1:1",
        "set-car!:2:2",
        "set-cdr!:2:2",
        "null?:1:1",
        "list?:1:1",
        "length:1:1",
        "reverse:1:1",
        "list-tail:2:2",
        "list-ref:2:2",
        "symbol?:1:1",
        "symbol->string:1:1",
        "symbol=?:2:9",
        "string->symbol:1:1",
        "char?:1:1",
        "char->integer:1:1",
        "integer->char:1:1",
        "char=?:2:9",
        "char<?:2:9",
        "char>?:2:9",
        "char<=?:2:9",
        "char>=?:2:9",
        "string?:1:1",
        "make-string:1:2",
        "string-length:1:1",
        "string-ref:2:2",
        "string-set!:3:3",
        "string-fill!:2:2",
        "string-copy:1:1",
        "substring:3:3",
        "string->list:1:1",
        "list->string:1:1",
        "string=?:2:9",
        "string<?:2:9",
        "string>?:2:9",
        "string<=?:2:9",
        "string>=?:2:9",
        "vector?:1:1",
        "make-vector:1:2",
        "vector-length:1:1",
        "vector-ref:2:2",
        "vector-set!:3:3",
        "vector-fill!:2:2",
        "vector->list:1:1",
        "list->vector:1:1",
        "procedure?:1:1",
    ] {
        let parts = row.split(':').collect::<Vec<_>>();
        let min = parts[1].parse::<usize>().unwrap();
        let max = parts[2].parse::<usize>().unwrap();
        rejected(&format!("({} {})", parts[0], vec!["#f"; min - 1].join(" ")));
        if max != 9 {
            rejected(&format!("({} {})", parts[0], vec!["#f"; max + 1].join(" ")));
        }
    }
}

#[derive(Clone)]
enum Tree {
    Leaf(u32),
    Pair(Box<Tree>, Box<Tree>),
}
impl Tree {
    fn new(n: u32, depth: usize) -> Self {
        if depth == 0 {
            Self::Leaf(n)
        } else {
            Self::Pair(
                Box::new(Self::new(2 * n + 1, depth - 1)),
                Box::new(Self::new(2 * n + 2, depth - 1)),
            )
        }
    }
    fn text(&self) -> String {
        match self {
            Self::Leaf(n) => n.to_string(),
            Self::Pair(a, d) => format!("({} . {})", a.text(), d.text()),
        }
    }
}
#[test]
fn all_composed_accessors_match_an_independent_tree() {
    let tree = Tree::new(0, 5);
    for depth in 2..=4 {
        for bits in 0..1 << depth {
            let path = (0..depth)
                .map(|i| if bits & (1 << i) == 0 { 'a' } else { 'd' })
                .collect::<String>();
            let mut expected = &tree;
            for direction in path.chars().rev() {
                let Tree::Pair(a, d) = expected else {
                    panic!("path exceeds model depth")
                };
                expected = if direction == 'a' { a } else { d };
            }
            let actual = eval(&format!("(c{path}r '{})", tree.text()));
            let expected =
                parrot_scheme_rust::read(&expected.text(), &Default::default()).unwrap()[0].write();
            assert_eq!(actual, expected, "c{path}r");
            rejected(&format!("(c{path}r '())"));
        }
    }
}

#[test]
fn character_conversion_matches_independent_scalar_values() {
    for cp in [
        0, 1, 0x7f, 0x80, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x1f600, 0x10ffff,
    ] {
        assert_eq!(
            eval(&format!("(char->integer (integer->char {cp}))")),
            cp.to_string()
        );
    }
}

#[test]
fn every_substring_matches_an_independent_scalar_slice() {
    let scalars = ['A', '\0', '\u{1f600}', '\u{301}', '\u{10ffff}'];
    let text = Datum::String(scalars.iter().collect()).write();
    for lo in 0..=scalars.len() {
        for hi in lo..=scalars.len() {
            assert_eq!(
                eval(&format!("(substring {text} {lo} {hi})")),
                Datum::String(scalars[lo..hi].iter().collect()).write()
            );
        }
    }
}
