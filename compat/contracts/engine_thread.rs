use parrot_scheme_rust::Engine;
fn main() {
    let engine = Engine::default();
    std::thread::spawn(move || drop(engine));
}
