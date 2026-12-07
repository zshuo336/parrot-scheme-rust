use parrot_scheme_rust::{Datum, ErrorKind, Vm};
use std::collections::BTreeMap;

#[test]
fn hashtable_noop_deletion_does_not_invalidate_callbacks_but_real_writes_do() {
    let mut vm = Vm::default();
    for (body, expected) in [
        (
            "(let ((t (make-eqv-hashtable))) (hashtable-set! t 1 41) \
          (hashtable-update! t 1 (lambda (v) (hashtable-delete! t 99) (+ v 1)) #f) \
          (list (hashtable-size t) (hashtable-ref t 1 #f)))",
            "(1 42)",
        ),
        (
            "(let ((t #f) (inside #f)) \
          (set! t (make-hashtable (lambda (x) 0) (lambda (a b) \
            (unless inside (set! inside #t) (hashtable-delete! t 99) (set! inside #f)) (= a b)))) \
          (hashtable-set! t 1 42) (hashtable-ref t 1 #f))",
            "42",
        ),
        (
            "(let ((t (make-eqv-hashtable))) (hashtable-set! t 1 41) \
          (guard (c ((assertion-violation? c) (hashtable-ref t 1 #f))) \
            (hashtable-update! t 1 (lambda (v) (hashtable-set! t 1 99) 42) #f)))",
            "99",
        ),
    ] {
        assert_eq!(
            vm.eval(&format!("(import (rnrs)) {body}")).unwrap().values,
            [expected]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

#[test]
fn hashtable_custom_hash_enumeration_keeps_bucket_order_and_shallow_identity() {
    let source = "(import (rnrs)) \
      (let ((t (make-hashtable (lambda (x) (mod x 2)) =)) (payload (vector 42))) \
        (for-each (lambda (x) (hashtable-set! t x payload)) '(1 2 3)) \
        (let-values (((keys vals) (hashtable-entries t))) \
          (let ((copy (hashtable-copy t #t))) \
            (hashtable-delete! t 1) (hashtable-delete! t 3) (hashtable-set! t 5 payload) \
            (list keys (hashtable-keys copy) (hashtable-keys t) \
              (for-all (lambda (v) (eq? v payload)) (vector->list vals)) \
              (eq? (hashtable-ref copy 1 #f) payload)))))";
    assert_eq!(
        Vm::default().eval(source).unwrap().values,
        ["(#(1 3 2) #(1 3 2) #(2 5) #t #t)"]
    );
}

#[test]
fn hashtable_immediate_domains_and_immutable_clear_priority_recover() {
    let mut vm = Vm::default();
    for operation in [
        "hashtable-size",
        "hashtable-mutable?",
        "hashtable-keys",
        "hashtable-equivalence-function",
        "hashtable-hash-function",
        "hashtable-copy",
    ] {
        assert_eq!(
            vm.eval(&format!("(import (rnrs)) ({operation} #f)"))
                .unwrap_err()
                .kind,
            ErrorKind::Assertion,
            "{operation}"
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
    for capacity in ["", " -1", " 1048576"] {
        let source = format!(
            "(import (rnrs)) (let ((t (make-eqv-hashtable))) (hashtable-set! t 1 42) \
             (let ((copy (hashtable-copy t))) (guard (c (else \
               (list (assertion-violation? c) (condition-message c) \
                     (hashtable-size copy) (hashtable-ref copy 1 #f)))) \
               (hashtable-clear! copy{capacity}))))"
        );
        assert_eq!(
            vm.eval(&source).unwrap().values,
            ["(#t \"embedded.ss:1:226 [assertion] Cannot modify immutable hashtable\" 1 42)"]
        );
        assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    }
}

fn same(source: &str, expected: &str) {
    let result = Vm::default()
        .eval(&format!(
            "(import (rnrs) (rnrs eval) (rnrs mutable-pairs)) {source}"
        ))
        .unwrap();
    assert_eq!(result.values, [expected]);
}
fn symbols(mask: u32) -> String {
    format!(
        "({})",
        (0..3)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("s{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    )
}
#[test]
fn every_subset_pair_matches_independent_bit_sets() {
    let mut source = String::from(
        "(define u (make-enumeration '(s0 s1 s2))) (define c (enum-set-constructor u)) (list ",
    );
    let mut expected = Vec::new();
    for x in 0..8 {
        for y in 0..8 {
            source.push_str(&format!("(let ((x (c '{})) (y (c '{}))) (list (enum-set->list (enum-set-union x y)) (enum-set->list (enum-set-intersection x y)) (enum-set->list (enum-set-difference x y)) (enum-set->list (enum-set-complement x)) (enum-set-subset? x y) (enum-set=? x y) (enum-set->list x) (enum-set->list y))) ",symbols(x),symbols(y)));
            expected.push(format!(
                "({} {} {} {} {} {} {} {})",
                symbols(x | y),
                symbols(x & y),
                symbols(x & !y),
                symbols(7 ^ x),
                if x & !y == 0 { "#t" } else { "#f" },
                if x == y { "#t" } else { "#f" },
                symbols(x),
                symbols(y)
            ));
        }
    }
    source.push(')');
    same(&source, &format!("({})", expected.join(" ")));
}
#[test]
fn every_small_cross_type_universe_and_subset_matches_projection_model() {
    let mut source = String::from("(list ");
    let mut expected = Vec::new();
    for ux in 0..8 {
        for uy in 0..8 {
            for x in 0..8 {
                if x & !ux != 0 {
                    continue;
                }
                for y in 0..8 {
                    if y & !uy != 0 {
                        continue;
                    }
                    source.push_str(&format!("(let* ((u (make-enumeration '{})) (v (make-enumeration '{})) (x ((enum-set-constructor u) '{})) (y ((enum-set-constructor v) '{})) (p (enum-set-projection x y))) (list (enum-set-subset? x y) (enum-set=? x y) (enum-set->list p) (enum-set->list (enum-set-union p y)))) ",symbols(ux),symbols(uy),symbols(x),symbols(y)));
                    expected.push(format!(
                        "({} {} {} {})",
                        if ux & !uy == 0 && x & !y == 0 {
                            "#t"
                        } else {
                            "#f"
                        },
                        if ux == uy && x == y { "#t" } else { "#f" },
                        symbols(x & uy),
                        symbols((x & uy) | y)
                    ));
                }
            }
        }
    }
    source.push(')');
    same(&source, &format!("({})", expected.join(" ")));
}
#[test]
fn indexer_requires_symbols_even_for_the_empty_universe() {
    same(
        "(define index (enum-set-indexer (make-enumeration '()))) (map (lambda (v) (guard (c ((assertion-violation? c) 'assertion)) (index v))) (list 'unknown 42 #f \"red\" '(red) '#(red) (lambda () 'red)))",
        "(#f assertion assertion assertion assertion assertion assertion)",
    );
}

#[test]
fn every_enumeration_procedure_checks_arity_and_set_domains() {
    for (name, arity) in [
        ("make-enumeration", 1),
        ("enum-set-universe", 1),
        ("enum-set-indexer", 1),
        ("enum-set-constructor", 1),
        ("enum-set->list", 1),
        ("enum-set-member?", 2),
        ("enum-set-subset?", 2),
        ("enum-set=?", 2),
        ("enum-set-union", 2),
        ("enum-set-intersection", 2),
        ("enum-set-difference", 2),
        ("enum-set-complement", 1),
        ("enum-set-projection", 2),
    ] {
        let mut counts = vec![arity - 1, arity + 1];
        if name != "make-enumeration" {
            counts.push(arity);
        }
        for count in counts {
            same(
                &format!(
                    "(guard (c ((assertion-violation? c) #t)) ({name}{}) #f)",
                    " #f".repeat(count)
                ),
                "#t",
            );
        }
    }
}
#[test]
fn all_short_sort_sequences_match_independent_stable_ordering() {
    let mut source = String::from("(define (less? x y) (< (car x) (car y))) (list ");
    let mut expected = Vec::new();
    for code in 0..81 {
        let mut encoded = code;
        let mut input = Vec::new();
        for index in 0..4 {
            input.push((encoded % 3, index));
            encoded /= 3;
        }
        let sequence = |pairs: &[(i32, i32)]| {
            format!(
                "({})",
                pairs
                    .iter()
                    .map(|(key, index)| format!("({key} {index})"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        let original = sequence(&input);
        input.sort_by_key(|row| row.0);
        let sorted = sequence(&input);
        source.push_str(&format!("(let* ((xs '{original}) (v (list->vector xs)) (w (list->vector xs)) (a (list-sort less? xs)) (b (vector-sort less? v))) (vector-sort! less? w) (list a (vector->list b) (vector->list w) xs (vector->list v))) "));
        expected.push(format!(
            "({sorted} {sorted} {sorted} {original} {original})"
        ));
    }
    source.push(')');
    same(&source, &format!("({})", expected.join(" ")));
}
#[test]
fn sort_comparison_counts_stay_within_n_log_n() {
    for n in [8u32, 32, 128, 512] {
        let source = format!(
            "(define count 0) (define (less? a b) (set! count (+ count 1)) (< a b)) (define xs (let loop ((n {n}) (out '())) (if (= n 0) out (loop (- n 1) (cons (mod (* n 17) {n}) out))))) "
        );
        for form in [
            "(list-sort less? xs)",
            "(vector-sort less? (list->vector xs))",
            "(vector-sort! less? (list->vector xs))",
        ] {
            same(
                &format!("{source}{form} (<= count {})", n * n.trailing_zeros()),
                "#t",
            );
        }
    }
}
#[test]
fn hashtable_collisions_and_updates_match_an_association_model() {
    let mut expected = BTreeMap::new();
    let mut source = String::from("(define h (make-hashtable (lambda (x) 0) =)) ");
    for step in 0..180 {
        let key = (step * 7 + step / 11) % 17;
        match step % 5 {
            0 => {
                source.push_str(&format!("(hashtable-delete! h {key}) "));
                expected.remove(&key);
            }
            1 | 2 => {
                source.push_str(&format!(
                    "(hashtable-update! h {key} (lambda (n) (+ n 3)) -9) "
                ));
                let old = expected.get(&key).copied().unwrap_or(-9);
                expected.insert(key, old + 3);
            }
            _ => {
                source.push_str(&format!("(hashtable-set! h {key} {step}) "));
                expected.insert(key, step);
            }
        }
    }
    source.push_str("(list (hashtable-size h) (map (lambda (k) (hashtable-ref h k 'missing)) '(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16)) (map (lambda (k) (hashtable-contains? h k)) '(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16)))");
    let values = (0..17)
        .map(|key| {
            expected.get(&key).map_or_else(
                || Datum::symbol("missing"),
                |value| Datum::Number(parrot_scheme_rust::Number::integer(*value)),
            )
        })
        .collect();
    let present = (0..17)
        .map(|key| Datum::Boolean(expected.contains_key(&key)))
        .collect();
    same(
        &source,
        &Datum::list(vec![
            Datum::Number(parrot_scheme_rust::Number::integer(expected.len() as i64)),
            Datum::list(values),
            Datum::list(present),
        ])
        .write(),
    );
}
#[test]
fn hashtable_public_arities_are_checked() {
    for (name, args) in [
        ("make-eq-hashtable", "0 0"),
        ("make-eqv-hashtable", "0 0"),
        ("make-hashtable", "symbol-hash"),
        ("hashtable?", ""),
        ("hashtable-size", "h h"),
        ("hashtable-ref", "h 'x"),
        ("hashtable-set!", "h 'x"),
        ("hashtable-delete!", "h"),
        ("hashtable-contains?", "h"),
        ("hashtable-update!", "h 'x values"),
        ("hashtable-copy", "h #t #t"),
        ("hashtable-clear!", "h 0 0"),
        ("hashtable-keys", ""),
        ("hashtable-entries", "h h"),
        ("hashtable-equivalence-function", ""),
        ("hashtable-hash-function", ""),
        ("hashtable-mutable?", ""),
        ("equal-hash", ""),
        ("string-hash", "\"a\" \"b\""),
        ("string-ci-hash", ""),
        ("symbol-hash", ""),
    ] {
        same(
            &format!(
                "(define h (make-eq-hashtable)) (guard (c ((assertion-violation? c) #t)) ({name} {args}) #f)"
            ),
            "#t",
        );
    }
}

#[test]
fn public_hashtable_hash_requires_a_procedure_without_rejecting_internal_eq_tables() {
    let mut vm = Vm::default();
    for hash in ["#f", "#t", "1", "'symbol", "'()", "'#()"] {
        for capacity in ["", " 0", " 17"] {
            let source = format!(
                "(import (rnrs)) (guard (c ((assertion-violation? c) #t) (else #f)) \
                 (make-hashtable {hash} eq?{capacity}) #f)"
            );
            assert_eq!(vm.eval(&source).unwrap().values, ["#t"], "{source}");
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
        }
    }
    for source in ["(make-hashtable #f eq?)", "(make-hashtable #f eq? 0)"] {
        assert_eq!(
            vm.eval(source).unwrap_err().kind,
            ErrorKind::Type,
            "{source}"
        );
        assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
    }
    for constructor in [
        "(make-eq-hashtable)",
        "(make-eq-hashtable 0)",
        "(make-eqv-hashtable)",
        "(make-eqv-hashtable 17)",
    ] {
        let source = format!(
            "(let ((h {constructor})) (hashtable-set! h 'key 42) \
             (list (hashtable-hash-function h) (hashtable-ref h 'key #f)))"
        );
        assert_eq!(vm.eval(&source).unwrap().values, ["(#f 42)"], "{source}");
    }
}
