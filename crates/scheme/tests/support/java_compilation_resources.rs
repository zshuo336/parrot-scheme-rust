use parrot_scheme_rust::{Engine, EngineConfig, ErrorKind, Limits, ResourceLimits};

fn engine(work: u64) -> Engine {
    Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                allocation_bytes: 8 << 20,
                source_bytes: 1 << 20,
                snapshot_bytes: 1 << 20,
                work_units: work,
            },
            ..Default::default()
        },
        ..Default::default()
    })
}
#[test]
fn long_import_prefixes_reserve_before_concatenating_exports() {
    let prefix = "a".repeat(60000);
    let source = format!("(import (prefix (prefix (rnrs) {prefix}) {prefix})) 42");
    let mut engine = engine(1_000_000_000);
    let error = engine.evaluate_named("prefix.ss", &source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Allocation"), "{error:?}");
    assert_eq!(
        engine.evaluate_named("reuse.ss", "42").unwrap().values,
        ["42"]
    );
}
#[test]
fn prefix_copying_consumes_work_and_preserves_binding_identity() {
    let source = format!("(import (prefix (rnrs) {})) 42", "p".repeat(1000));
    let mut engine = engine(100000);
    let error = engine.evaluate_named("work.ss", &source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Work"), "{error:?}");
    assert_eq!(
        engine.evaluate_named("reuse.ss", "42").unwrap().values,
        ["42"]
    );
    assert_eq!(
        engine
            .evaluate_named("aliases.ss", "(import (prefix (rnrs) p:)) (p:+ 20 22)")
            .unwrap()
            .values,
        ["42"]
    );
}
#[test]
fn import_phase_products_share_evaluation_allocation_budget() {
    let mut source = String::from("(import (for (rnrs) run expand");
    for i in 2..202 {
        source.push_str(&format!(" (meta {i})"));
    }
    source.push_str(")) 42");
    let mut engine = engine(1_000_000_000);
    let error = engine.evaluate_named("phases.ss", &source).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Resource);
    assert!(error.message.contains("Allocation"), "{error:?}");
    assert_eq!(
        engine
            .evaluate_named("after-phase.ss", "42")
            .unwrap()
            .values,
        ["42"]
    );
}
