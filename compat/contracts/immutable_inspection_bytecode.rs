use parrot_scheme_rust::Inspection;
fn reject(mut result:Inspection) { result.bytecode().clear(); }
fn main() {}
