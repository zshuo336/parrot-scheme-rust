use parrot_scheme_host_metadata::HostMetadata;
use parrot_scheme_rust::{
    HostType, NativeLibrary,
    host_contract::{Declaration, Effect, HostFunctionSpec, Kind, Schema, ThreadPolicy},
};
use std::{collections::BTreeMap, time::Duration};

fn main() {
    let effects = [
        Effect::Pure,
        Effect::DeviceRead,
        Effect::UiRead,
        Effect::UiWrite,
        Effect::StorageRead,
        Effect::StorageWrite,
        Effect::Network,
        Effect::Events,
        Effect::Log,
    ];
    let kinds = [
        Kind::Any,
        Kind::Boolean,
        Kind::ExactInteger,
        Kind::String,
        Kind::Symbol,
        Kind::Bytevector,
        Kind::Vector,
        Kind::Procedure,
    ];
    let names = [
        "pure",
        "device",
        "ui",
        "write",
        "read",
        "store",
        "network",
        "\u{ff21}",
        "\u{10400}",
    ];
    let mut exports = BTreeMap::new();
    for (i, effect) in effects.into_iter().enumerate() {
        let spec = HostFunctionSpec::new(Declaration {
            capability: "probe.read".into(),
            effect,
            thread: if i == 0 {
                ThreadPolicy::Owner
            } else {
                ThreadPolicy::OwnerNonMain
            },
            minimum_arguments: i % 2,
            arguments: vec![Schema::new(kinds[i % kinds.len()], i * 3).unwrap()],
            results: vec![Schema::reference(&HostType::<u8>::new("node").unwrap())],
            cost_units: i as u64 + 1,
            maximum_wait: Duration::from_nanos(i as u64 * 1_000_000_000 + 1),
        })
        .unwrap();
        let function = spec
            .synchronous(
                |_, _| panic!("unexpected admission"),
                |_, _| panic!("unexpected callback"),
            )
            .unwrap();
        exports.insert(names[i].to_owned(), function);
    }
    let library = NativeLibrary::new("parrot probe", vec![0, i64::MAX], exports).unwrap();
    println!("{}", HostMetadata::document(&library).unwrap().as_json());
}
