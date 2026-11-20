use parrot_scheme_rust::NativeFunction;
use std::time::Duration;
fn main() {
    let _ = NativeFunction::new(0, 0, |context, _| {
        std::thread::spawn(move || context.pending(Duration::from_secs(1), || Ok(()), || Ok(())));
        Ok(vec![])
    });
}
