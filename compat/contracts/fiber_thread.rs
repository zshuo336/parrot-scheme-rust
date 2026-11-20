use parrot_scheme_rust::Engine;
fn main() {
    let mut engine = Engine::default();
    let fiber = engine.start("42").unwrap();
    std::thread::spawn(move || { let _ = fiber.run_slice(1); let _ = fiber.close(); });
}
