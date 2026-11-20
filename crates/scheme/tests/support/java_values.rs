use parrot_scheme_rust::{Datum, ErrorKind, Root, ValueKind, Vm};

#[test]
fn typed_embedding_keeps_numbers_null_false_and_unspecified_distinct() {
    let mut vm = Vm::default();
    let value = eval(&mut vm, "42");
    assert_eq!(vm.value_kind(&value).unwrap(), ValueKind::Number);
    let null = vm.import_value(&Datum::list(vec![]), false).unwrap();
    let false_value = vm.import_value(&Datum::Boolean(false), false).unwrap();
    let unspecified = vm.import_value(&Datum::Unspecified, false).unwrap();
    assert_ne!(null, false_value);
    assert_ne!(null, unspecified);
    assert_eq!(vm.value_kind(&null).unwrap(), ValueKind::Null);
    assert_eq!(vm.value_kind(&false_value).unwrap(), ValueKind::Boolean);
    assert_eq!(vm.value_kind(&unspecified).unwrap(), ValueKind::Unspecified);
}

#[test]
fn invalid_utf16_cannot_construct_a_host_string_symbol_or_program_argument() {
    for units in [&[0xd800][..], &[0xdc00][..], &[0xd800, 0x41][..]] {
        assert!(String::from_utf16(units).is_err());
        assert!(String::from_utf16(units).map(Datum::String).is_err());
        assert!(String::from_utf16(units).map(Datum::Symbol).is_err());
    }
}

fn eval(vm: &mut Vm, source: &str) -> Root {
    vm.eval(source).unwrap().objects.remove(0)
}
fn pair(vm: &Vm, value: &Root) {
    assert_eq!(vm.value_kind(value).unwrap(), ValueKind::Pair);
}
fn literal_pair(vm: &mut Vm, value: &Root) {
    pair(vm, value);
    assert!(!vm.value_is_mutable(value).unwrap());
    let false_value = vm.import_value(&Datum::Boolean(false), false).unwrap();
    let null = vm.import_value(&Datum::list(vec![]), false).unwrap();
    assert_eq!(
        vm.set_pair_car(value, &false_value).unwrap_err().kind,
        ErrorKind::Assertion
    );
    assert_eq!(
        vm.set_pair_cdr(value, &null).unwrap_err().kind,
        ErrorKind::Assertion
    );
}

#[test]
fn wholly_static_lists() {
    let mut vm = Vm::default();
    let p = eval(&mut vm, "`((1 2) 3 . 4)");
    pair(&vm, &p);
    literal_pair(&mut vm, &p);
    let a = vm.pair_car(&p).unwrap();
    literal_pair(&mut vm, &a);
    let b = vm.pair_cdr(&p).unwrap();
    literal_pair(&mut vm, &b);
    assert_eq!(vm.write_value(&p).unwrap(), "((1 2) 3 . 4)");
}
#[test]
fn static_suffixes() {
    let mut vm = Vm::default();
    let p = eval(&mut vm, "(let ((x 3)) `((1 2) ,x 4 5))");
    pair(&vm, &p);
    let a = vm.pair_car(&p).unwrap();
    literal_pair(&mut vm, &a);
    let b = vm.pair_cdr(&p).unwrap();
    pair(&vm, &b);
    let suffix = vm.pair_cdr(&b).unwrap();
    literal_pair(&mut vm, &suffix);
    assert_eq!(vm.write_value(&p).unwrap(), "((1 2) 3 4 5)");
}
#[test]
fn static_vectors() {
    let mut vm = Vm::default();
    let v = eval(&mut vm, "`#((1 2) #(3 4))");
    assert_eq!(vm.value_kind(&v).unwrap(), ValueKind::Vector);
    assert!(!vm.value_is_mutable(&v).unwrap());
    let a = vm.vector_ref(&v, 0).unwrap();
    literal_pair(&mut vm, &a);
    let b = vm.vector_ref(&v, 1).unwrap();
    assert_eq!(vm.value_kind(&b).unwrap(), ValueKind::Vector);
    assert!(!vm.value_is_mutable(&b).unwrap());
    let f = vm.import_value(&Datum::Boolean(false), false).unwrap();
    assert_eq!(
        vm.set_vector_ref(&v, 0, &f).unwrap_err().kind,
        ErrorKind::Assertion
    );
}
#[test]
fn dynamic_vectors() {
    let mut vm = Vm::default();
    let v = eval(&mut vm, "(let ((x 3)) `#((1 2) ,x #(4 5)))");
    assert_eq!(vm.value_kind(&v).unwrap(), ValueKind::Vector);
    let a = vm.vector_ref(&v, 0).unwrap();
    literal_pair(&mut vm, &a);
    let b = vm.vector_ref(&v, 2).unwrap();
    assert_eq!(vm.value_kind(&b).unwrap(), ValueKind::Vector);
    assert!(!vm.value_is_mutable(&b).unwrap());
    assert_eq!(vm.write_value(&v).unwrap(), "#((1 2) 3 #(4 5))");
}
#[test]
fn inactive_markers() {
    let mut vm = Vm::default();
    let p = eval(&mut vm, "`(quasiquote ((unquote x) (unquote-splicing y)))");
    pair(&vm, &p);
    literal_pair(&mut vm, &p);
    let tail = vm.pair_cdr(&p).unwrap();
    literal_pair(&mut vm, &tail);
    pair(&vm, &tail);
    let operands = vm.pair_car(&tail).unwrap();
    pair(&vm, &operands);
    literal_pair(&mut vm, &operands);
    let a = vm.pair_car(&operands).unwrap();
    literal_pair(&mut vm, &a);
    let b = vm.pair_cdr(&operands).unwrap();
    pair(&vm, &b);
    let b = vm.pair_car(&b).unwrap();
    literal_pair(&mut vm, &b);
    assert_eq!(
        vm.write_value(&p).unwrap(),
        "(quasiquote ((unquote x) (unquote-splicing y)))"
    );
}
#[test]
fn active_nested_markers() {
    let mut vm = Vm::default();
    let p = eval(&mut vm, "(let ((x 7)) ``((a b) ,,x))");
    pair(&vm, &p);
    let tail = vm.pair_cdr(&p).unwrap();
    pair(&vm, &tail);
    let body = vm.pair_car(&tail).unwrap();
    pair(&vm, &body);
    let a = vm.pair_car(&body).unwrap();
    literal_pair(&mut vm, &a);
    assert_eq!(
        vm.write_value(&p).unwrap(),
        "(quasiquote ((a b) (unquote 7)))"
    );
}
#[test]
fn renamed_markers() {
    let mut vm = Vm::default();
    let p = eval(
        &mut vm,
        "(import (prefix (rnrs base) s:)) (s:quasiquote ((s:unquote) 1 2))",
    );
    literal_pair(&mut vm, &p);
    let p = eval(&mut vm, "(let ((unquote #f)) `((unquote 1 2)))");
    pair(&vm, &p);
    literal_pair(&mut vm, &p);
    let a = vm.pair_car(&p).unwrap();
    literal_pair(&mut vm, &a);
    assert_eq!(vm.write_value(&p).unwrap(), "((unquote 1 2))");
}
#[test]
fn macro_markers() {
    let mut vm = Vm::default();
    let p = eval(
        &mut vm,
        "(define-syntax q (syntax-rules () ((_ x) `((a b) ,x)))) (let ((quasiquote #f) (unquote #f) (cons #f)) (q 9))",
    );
    pair(&vm, &p);
    let a = vm.pair_car(&p).unwrap();
    literal_pair(&mut vm, &a);
    assert_eq!(vm.write_value(&p).unwrap(), "((a b) 9)");
}
#[test]
fn repeated_literals() {
    let mut vm = Vm::default();
    let results = eval(&mut vm, "(define (f n) `((1 2) ,n 4)) (list (f 5) (f 6))");
    pair(&vm, &results);
    let first = vm.pair_car(&results).unwrap();
    pair(&vm, &first);
    let tail = vm.pair_cdr(&results).unwrap();
    pair(&vm, &tail);
    let second = vm.pair_car(&tail).unwrap();
    pair(&vm, &second);
    for value in [&first, &second] {
        let a = vm.pair_car(value).unwrap();
        literal_pair(&mut vm, &a);
        let b = vm.pair_cdr(value).unwrap();
        pair(&vm, &b);
        let suffix = vm.pair_cdr(&b).unwrap();
        literal_pair(&mut vm, &suffix);
    }
    assert_eq!(vm.write_value(&first).unwrap(), "((1 2) 5 4)");
    assert_eq!(vm.write_value(&second).unwrap(), "((1 2) 6 4)");
}
#[test]
fn cyclic_writer() {
    let mut vm = Vm::default();
    let cycle = eval(&mut vm, "(define a (cons 1 '())) (set-cdr! a a) a");
    assert_eq!(
        vm.write_value(&cycle).unwrap_err().kind,
        ErrorKind::Assertion
    );
}
#[test]
fn symbol_names() {
    let mut vm = Vm::default();
    for name in ["123", "a b", ".", "#t", "a|b", "1+i", "a\0b"] {
        let expected = Datum::symbol(name);
        let result = eval(&mut vm, &format!("'{}", expected.write()));
        assert_eq!(vm.export_value(&result).unwrap(), expected);
    }
}
#[test]
fn roots_survive_gc_and_reject_foreign_vms() {
    let mut vm = Vm::default();
    let p = eval(&mut vm, "(list 1 2)");
    let procedure = eval(&mut vm, "(lambda (p) (set-car! p (+ 1 (car p))) p)");
    for i in 2..20 {
        vm.eval("(vector 4 5 6)").unwrap();
        vm.collect_garbage();
        let result = vm
            .call_value(&procedure, core::slice::from_ref(&p))
            .unwrap();
        assert_eq!(result.values, [format!("({i} 2)")]);
        assert!(vm.value_eqv(&p, &result.objects[0]).unwrap());
    }
    let mut other = Vm::default();
    assert_eq!(other.value_kind(&p).unwrap_err().kind, ErrorKind::State);
    assert_eq!(other.export_value(&p).unwrap_err().kind, ErrorKind::State);
    assert_eq!(
        other
            .call_value(&procedure, std::slice::from_ref(&p))
            .unwrap_err()
            .kind,
        ErrorKind::State
    );
    let local = other.import_value(&Datum::Boolean(false), false).unwrap();
    assert_eq!(
        vm.set_pair_car(&p, &local).unwrap_err().kind,
        ErrorKind::State
    );
    assert_eq!(vm.write_value(&p).unwrap(), "(19 2)");
}
