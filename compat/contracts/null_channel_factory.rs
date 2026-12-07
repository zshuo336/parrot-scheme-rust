use parrot_scheme_rust::OwnedChannels;
use std::time::Duration;
fn main() { let _ = OwnedChannels::new(None, Duration::from_secs(1)); }
