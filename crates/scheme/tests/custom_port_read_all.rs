use parrot_scheme_rust::Vm;

#[test]
fn read_all_stops_at_first_eof_with_or_without_preceding_data() {
    for (source, expected) in [
        (include_str!("fixtures/read_all/text-one.ss"), "\"A\""),
        (include_str!("fixtures/read_all/text-empty.ss"), "eof"),
        (include_str!("fixtures/read_all/binary-one.ss"), "#vu8(65)"),
        (include_str!("fixtures/read_all/binary-empty.ss"), "eof"),
    ] {
        assert_eq!(
            Vm::default()
                .eval_named("segment.ss", source)
                .unwrap()
                .values,
            [expected]
        );
    }
}

#[test]
fn read_all_checks_capacity_only_at_the_limit_and_preserves_the_next_byte() {
    let source = include_str!("fixtures/read_all/capacity.ss");
    assert_eq!(
        Vm::default().eval(source).unwrap().values,
        ["(1048576 limit 0 #t)"]
    );
}
