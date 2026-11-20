use parrot_scheme_rust::{NativeContext, NativeFunction};
use std::sync::Mutex;
static SAVED: Mutex<Option<&'static mut NativeContext<'static>>> = Mutex::new(None);
fn main() {
    let _ = NativeFunction::new(0, 0, |context, _| {
        *SAVED.lock().unwrap() = Some(context);
        Ok(vec![])
    });
}
