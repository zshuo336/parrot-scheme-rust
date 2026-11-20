use parrot_scheme_rust::NativeFunction;
fn main() { let _ = NativeFunction::asynchronous(0, 0, |_, _| Ok(None)); }
