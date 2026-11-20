use parrot_scheme_rust::{HostIo, HostIoResult, HostStream};
use std::{
    io::{self, Read, Write},
    process::ExitCode,
    sync::Arc,
};
struct Stdio;
impl HostIo for Stdio {
    fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
        Ok(io::stdin().lock().read(buffer)?)
    }
    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        match stream {
            HostStream::Output => io::stdout().lock().write_all(bytes)?,
            HostStream::Error => io::stderr().lock().write_all(bytes)?,
        }
        Ok(())
    }
    fn flush(&self, stream: HostStream) -> HostIoResult<()> {
        match stream {
            HostStream::Output => io::stdout().lock().flush()?,
            HostStream::Error => io::stderr().lock().flush()?,
        }
        Ok(())
    }
}
fn main() -> ExitCode {
    ExitCode::from(parrot_scheme_rust_cli::run(
        &std::env::args().skip(1).collect::<Vec<_>>(),
        Arc::new(Stdio),
    ) as u8)
}
