fn charge(context: &parrot_scheme_rust::NativeContext<'_>) {
    context.charge_work(-1u64).unwrap();
}
fn main() {}
