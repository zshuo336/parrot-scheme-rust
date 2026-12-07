use super::*;
use crate::{ResourceLimits, resources::ResourceBudget};
use alloc::format;

fn located(source: &str) -> Vec<crate::LocatedDatum> {
    crate::DatumReader::new("test.ss", source, Limits::default())
        .unwrap()
        .read_all()
        .unwrap()
}

fn expansion(allocation: u64, work: u64) -> Expansion {
    let mut expansion = Expansion::default();
    expansion.budget = Some(
        ResourceBudget::new(ResourceLimits {
            allocation_bytes: allocation,
            source_bytes: 0,
            snapshot_bytes: 0,
            work_units: work,
        })
        .unwrap(),
    );
    expansion
}

#[test]
fn long_literal_copy_cannot_bypass_allocation_budget() {
    let mut expansion = expansion(4096, 1_000_000);
    expansion.locations = located(&format!("\"{}\"", "a".repeat(65536)));
    match compile_libraries(&Limits::default(), &[], &mut expansion, &[]) {
        Err(error) => assert_eq!(error.kind, ErrorKind::Resource),
        Ok(_) => panic!("Compiler literal copy bypassed allocation budget"),
    }
}

#[test]
fn long_literal_copy_cannot_bypass_work_budget() {
    let mut expansion = expansion(1 << 20, 100);
    expansion.locations = located(&format!("\"{}\"", "a".repeat(65536)));
    match compile_libraries(&Limits::default(), &[], &mut expansion, &[]) {
        Err(error) => assert_eq!(error.kind, ErrorKind::Resource),
        Ok(_) => panic!("Compiler literal copy bypassed work budget"),
    }
}

#[test]
fn unused_library_body_copy_still_consumes_allocation_budget() {
    let sources = located(&format!(
        "(library (large) (export value) (import (rnrs)) (define value \"{}\"))",
        "a".repeat(65536)
    ));
    let mut expansion = expansion(4096, 1_000_000);
    expansion.locations = located("#t");
    match compile_libraries(&Limits::default(), &sources, &mut expansion, &[]) {
        Err(error) => assert_eq!(error.kind, ErrorKind::Resource),
        Ok(_) => panic!("Unused library body copy bypassed allocation budget"),
    }
}

#[test]
fn dynamic_expression_copy_cannot_bypass_work_budget() {
    let form = RuntimeDatum::String("a".repeat(65536));
    let mut expansion = expansion(1 << 20, 100);
    match compile_expression(
        &form,
        &Limits::default(),
        Default::default(),
        Realm::default(),
        &mut expansion,
        None,
    ) {
        Err(error) => assert_eq!(error.kind, ErrorKind::Resource),
        Ok(_) => panic!("Dynamic expression copy bypassed work budget"),
    }
}

#[test]
fn ordinary_and_cancelled_inputs_keep_original_compilation_contract() {
    let limits = Limits::default();
    let source = "(import (rnrs)) (define x 41) (+ x 1)";
    let mut owner = expansion(1 << 20, 1_000_000);
    owner.locations = located(source);
    compile_libraries(&limits, &[], &mut owner, &[])
        .unwrap()
        .verify()
        .unwrap();
    let mut cancelled = expansion(1 << 20, 1_000_000);
    cancelled.locations = located(source);
    cancelled.cancellation.cancel();
    match compile_libraries(&limits, &[], &mut cancelled, &[]) {
        Err(error) => assert_eq!(error.kind, ErrorKind::Cancelled),
        Ok(_) => panic!("Cancelled compiler input was accepted"),
    }
}
