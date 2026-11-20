use parrot_scheme_rust::NativeFunction;
fn main() {
    let _ = NativeFunction::new(0, 0, |_, arguments| {
        arguments.clear();
        Ok(vec![])
    });
}
