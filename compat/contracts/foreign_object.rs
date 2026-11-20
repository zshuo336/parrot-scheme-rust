use parrot_scheme_rust::Vm;
struct ForeignObject;
fn main() { let _ = Vm::default().import_value(&ForeignObject, false); }
