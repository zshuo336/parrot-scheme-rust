use parrot_scheme_rust::{NativeContext, NativeFunction, Result};
use std::sync::Mutex;
use std::time::Duration;

fn main() -> Result<()> {
    let saved: &'static Mutex<Option<&'static mut NativeContext<'static>>> =
        Box::leak(Box::new(Mutex::new(None)));
    let _read = NativeFunction::new(0, 0, move |cx, _| {
        let result = cx.integer(1)?;
        *saved.lock().unwrap() = Some(cx);
        Ok(vec![result])
    })?;
    if let Some(cx) = saved.lock().unwrap().take() {
        cx.pending(Duration::from_secs(1), || Ok(()), || Ok(()))?;
    }
    Ok(())
}
