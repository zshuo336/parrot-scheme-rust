use parrot_scheme_rust::ExpansionStep;
fn reject(mut step:ExpansionStep) { step.identifiers().clear(); }
fn main() {}
