use parrot_scheme_rust::host_registry::{HostAuthority, HostIdentity};
use parrot_scheme_rust::{Clock, Engine, EngineConfig};
use std::io::{self, BufRead};
use std::sync::Arc;
use std::time::Duration;

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> u64 {
        0
    }
}

fn main() {
    let engine = Engine::new(EngineConfig::default());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('\t').collect();
        let scalar = char::from_u32(u32::from_str_radix(fields[2], 16).unwrap()).unwrap();
        let text = scalar.to_string().repeat(fields[3].parse().unwrap());
        let selected = |field: &str| {
            if fields[1] == field {
                text.clone()
            } else {
                field.into()
            }
        };
        let accepted = fields[4].parse::<u64>().is_ok_and(|epoch| {
            HostIdentity::new(&engine, selected("task"), selected("attempt"), epoch)
                .and_then(|id| {
                    HostAuthority::new(
                        id,
                        selected("trace"),
                        Default::default(),
                        1,
                        Duration::from_secs(1),
                        Arc::new(FixedClock),
                    )
                })
                .is_ok()
        });
        println!("{}\t{}", fields[0], accepted);
    }
}
