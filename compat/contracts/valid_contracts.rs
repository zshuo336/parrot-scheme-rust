use parrot_scheme_rust::{Cancellation, Datum, Engine, HostType, NativeFunction, Vm};
fn main() {
    let cancellation = Cancellation::default();
    std::thread::spawn(move || cancellation.cancel()).join().unwrap();
    let vm = Vm::default();
    std::thread::spawn(move || drop(vm)).join().unwrap();
    let mut engine = Engine::default();
    let fiber = engine.start("42").unwrap();
    fiber.run_slice(100).unwrap();
    let token = HostType::<String>::new("text").unwrap();
    let _ = token.wrap(String::new());
    let _ = NativeFunction::new(0, 0, |context, _| Ok(vec![context.import(&Datum::Boolean(true))?])).unwrap();
}
