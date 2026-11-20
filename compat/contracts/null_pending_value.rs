use parrot_scheme_rust::PendingToken;
fn invalid(token: PendingToken) { let _ = token.succeed(vec![None]); }
fn main() {}
