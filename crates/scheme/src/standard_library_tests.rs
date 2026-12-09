use super::STANDARD;
use crate::{ErrorKind, Vm};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
};

#[test]
fn every_standard_value_export_resolves_to_a_procedure() {
    let mut sources = BTreeMap::new();
    for (library, values, _) in STANDARD {
        for name in *values {
            sources.entry(*name).or_insert_with(|| {
                format!("(import (only (rnrs base) procedure?) (only (rnrs {library}) {name})) (procedure? {name})")
            });
        }
    }
    let mut vm = Vm::default();
    let mut missing = BTreeSet::new();
    for (name, source) in sources {
        match vm.eval_named("export.ss", &source) {
            Ok(result) => assert_eq!(result.values, ["#t"], "{name}"),
            Err(error) => {
                assert_eq!(error.kind, ErrorKind::Unsupported, "{name}: {error:?}");
                missing.insert(name);
            }
        }
    }
    let expected = BTreeSet::new();
    assert_eq!(missing, expected, "Standard value exports changed");
}

#[test]
fn io_libraries_share_section_eight_condition_bindings() {
    let bindings = |library: &str| {
        let forms = crate::reader::read(library, &crate::Limits::default()).unwrap();
        crate::libraries::reference(&forms[0]).unwrap()
    };
    let ports = bindings("(rnrs io ports)");
    for library in ["(rnrs files)", "(rnrs io simple)"] {
        let exports = bindings(library);
        let mut shared = 0;
        let mut ports_only = 0;
        for (name, binding) in ports.iter() {
            if name.starts_with("&i/o") || name.starts_with("i/o-") || name.starts_with("make-i/o-")
            {
                if name.contains("encoding") || name.contains("decoding") {
                    assert!(!exports.contains_key(name), "{library} {name}");
                    ports_only += 1;
                } else {
                    assert_eq!(exports.get(name), Some(binding), "{library} {name}");
                    shared += 1;
                }
            }
        }
        assert_eq!((shared, ports_only), (33, 7));
    }
}
