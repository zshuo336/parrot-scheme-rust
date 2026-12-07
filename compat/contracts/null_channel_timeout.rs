use parrot_scheme_rust::{Channels, OwnedChannels};
fn main() { let _ = OwnedChannels::new(|| -> parrot_scheme_rust::HostIoResult<Channels> { unreachable!() }, None); }
