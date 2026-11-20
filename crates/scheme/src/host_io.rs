use crate::{
    Error, ErrorKind, Result, Vm,
    heap::{Object, Value},
};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostStream {
    Output,
    Error,
}
pub type HostIoResult<T> = core::result::Result<T, Box<dyn core::error::Error + Send + Sync>>;

/// 标准端口借用这些流。关闭 Scheme 端口不会关闭宿主流。
pub trait HostIo: Send + Sync {
    fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize>;
    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()>;
    fn flush(&self, stream: HostStream) -> HostIoResult<()>;
}
impl Vm {
    pub fn set_host_io(&mut self, host: Option<Arc<dyn HostIo>>) -> Result<()> {
        if self.is_running() {
            return Err(Error::new(
                ErrorKind::State,
                "Cannot change host streams while running",
            ));
        }
        self.host_io = host;
        Ok(())
    }
    pub(crate) fn host_failure(
        &mut self,
        port: Value,
        read: bool,
        cause: Box<dyn core::error::Error + Send + Sync>,
    ) -> Error {
        let mut error = Error::new(ErrorKind::Io, "Host stream operation failed");
        error.cause = Some(Arc::from(cause));
        let condition = (|| {
            let port = self.condition("&i/o-port", alloc::vec![port])?;
            let operation =
                self.condition(if read { "&i/o-read" } else { "&i/o-write" }, Vec::new())?;
            self.heap
                .alloc(Object::Condition(alloc::vec![port, operation]))
        })();
        if let Ok(condition) = condition {
            error.condition = Some(Box::new(self.roots.keep(condition)));
        }
        error
    }
    pub(crate) fn host_write(
        &mut self,
        port: Value,
        stream: HostStream,
        bytes: &[u8],
    ) -> Result<()> {
        self.cancellation.check()?;
        let total = self.host_output_bytes.saturating_add(bytes.len());
        if total > self.limits.output_bytes {
            return Err(Error::new(ErrorKind::Resource, "Output limit exceeded"));
        }
        self.host_output_bytes = total;
        if let Some(host) = self.host_io.clone() {
            for byte in bytes {
                self.cancellation.check()?;
                if let Err(cause) = host.write(stream, core::slice::from_ref(byte)) {
                    return Err(self.host_failure(port, false, cause));
                }
            }
        } else {
            let index = usize::from(stream == HostStream::Error);
            self.capture_bytes[index].extend_from_slice(bytes);
            self.decode_capture(index, false)?;
        }
        self.cancellation.check()
    }
    fn decode_capture(&mut self, index: usize, finish: bool) -> Result<()> {
        let mut remaining = core::mem::take(&mut self.capture_bytes[index]);
        let mut text = String::new();
        while !remaining.is_empty() {
            match core::str::from_utf8(&remaining) {
                Ok(valid) => {
                    text.push_str(valid);
                    remaining.clear();
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    text.push_str(
                        core::str::from_utf8(&remaining[..valid]).expect("valid UTF-8 prefix"),
                    );
                    if let Some(invalid) = error.error_len() {
                        text.push('\u{fffd}');
                        remaining.drain(..valid + invalid);
                    } else {
                        remaining.drain(..valid);
                        if finish {
                            text.push('\u{fffd}');
                            remaining.clear();
                        }
                        break;
                    }
                }
            }
        }
        self.capture_bytes[index] = remaining;
        if index == 0 {
            self.output(&text)?;
        } else {
            self.error_output.push_str(&text);
        }
        Ok(())
    }
    pub(crate) fn finish_host_io(&mut self) -> Result<()> {
        if self.host_finished {
            return Ok(());
        }
        self.host_finished = true;
        self.decode_capture(0, true)?;
        self.decode_capture(1, true)?;
        let Some(host) = self.host_io.clone() else {
            return Ok(());
        };
        let mut failures = Vec::new();
        for stream in [HostStream::Output, HostStream::Error] {
            if let Err(cause) = host.flush(stream) {
                let index = if stream == HostStream::Output { 1 } else { 2 };
                let port = self
                    .current_ports
                    .get(index)
                    .cloned()
                    .unwrap_or(Value::Unspecified);
                failures.push(self.host_failure(port, false, cause));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            let mut first = failures.remove(0);
            first.suppressed = failures;
            Err(first)
        }
    }
}
