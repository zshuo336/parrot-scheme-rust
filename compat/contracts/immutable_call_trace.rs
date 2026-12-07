use parrot_scheme_rust::{Error, ErrorKind};
fn main() {
    let error = Error::new(ErrorKind::State, "failure");
    error.call_trace().frames().clear();
}
