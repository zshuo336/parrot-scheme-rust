use parrot_scheme_rust::NativeFunction;
fn main() { let _ = NativeFunction::new(0, 0, |_, _| Ok(vec![None])); }
