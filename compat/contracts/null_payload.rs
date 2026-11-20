use parrot_scheme_rust::HostType;
fn main() {
    let kind = HostType::<String>::new("text").unwrap();
    let _ = kind.wrap(None);
}
