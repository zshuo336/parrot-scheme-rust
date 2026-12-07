use parrot_scheme_rust::{HostIo, HostIoResult, HostStream, Vm};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

struct Stream {
    at: usize,
    calls: AtomicUsize,
    bytes: Mutex<Vec<u8>>,
}
impl HostIo for Stream {
    fn read(&self, _: &mut [u8]) -> HostIoResult<usize> {
        Ok(0)
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
    fn write(&self, _: HostStream, chunk: &[u8]) -> HostIoResult<()> {
        for byte in chunk {
            if self.calls.fetch_add(1, Ordering::Relaxed) + 1 == self.at {
                return Err("probe".into());
            }
            self.bytes.lock().unwrap().push(*byte);
        }
        Ok(())
    }
}
#[test]
fn utf16_retry_after_partial_host_write_matches_the_jvm() {
    let expected = [
        "feff00410042005a",
        "005a",
        "fe005a",
        "feff005a",
        "feff00005a",
        "feff0041005a",
        "feff004100005a",
    ];
    for (at, expected_bytes) in expected.into_iter().enumerate() {
        let stream = Arc::new(Stream {
            at,
            calls: AtomicUsize::new(0),
            bytes: Mutex::default(),
        });
        let mut vm = Vm::default();
        vm.set_host_io(Some(stream.clone())).unwrap();
        let result = vm
            .eval(
                r#"(import (rnrs))
(define p (transcoded-port (standard-output-port) (make-transcoder (utf-16-codec))))
(define outcome
  (guard (c ((and (i/o-write-error? c) (eq? (i/o-error-port c) p)) 'caught))
    (put-string p "AB")
    'ok))
(put-char p #\Z)
outcome"#,
            )
            .unwrap();
        let returned = &result.values[0];
        let bytes = stream.bytes.lock().unwrap();
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(returned, if at == 0 { "ok" } else { "caught" });
        assert_eq!(hex, expected_bytes, "failed write {at}");
    }
}
