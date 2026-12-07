#[cfg(feature = "std")]
use parrot_scheme_rust::{Engine, EngineConfig};
use parrot_scheme_rust::{
    Error, ErrorKind, Limits, NativeFunction, NativeLibrary, ResourceLimits, ResourceUsage, Vm,
};
use std::collections::BTreeMap;
#[cfg(feature = "std")]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(feature = "std")]
use std::time::Duration;

fn limits(bytes: u64) -> ResourceLimits {
    ResourceLimits {
        allocation_bytes: bytes,
        source_bytes: bytes.min(1 << 20),
        snapshot_bytes: bytes.min(1 << 20),
        ..Default::default()
    }
}
fn vm(resources: ResourceLimits) -> Vm {
    Vm::new(Limits {
        resources,
        ..Default::default()
    })
    .unwrap()
}
fn resource(error: Error, domain: &str) {
    assert_eq!(error.kind, ErrorKind::Resource, "{error:?}");
    assert!(error.message.contains(domain), "{error:?}");
}
fn bounded(usage: ResourceUsage, limits: ResourceLimits) {
    assert!(usage.allocation_bytes <= limits.allocation_bytes);
    assert!(usage.source_bytes <= limits.source_bytes);
    assert!(usage.snapshot_bytes <= limits.snapshot_bytes);
    assert!(usage.work_units <= limits.work_units);
}

#[test]
fn source_scanning_and_compilation_share_the_work_ledger() {
    let mut machine = vm(ResourceLimits {
        work_units: 100,
        ..limits(32 << 20)
    });
    resource(
        machine
            .eval(&format!(";{}\n42", "x".repeat(1000)))
            .unwrap_err(),
        "Work",
    );
    let mut machine = vm(ResourceLimits {
        work_units: 100_000,
        ..limits(32 << 20)
    });
    let result = machine.eval("(+ 40 2)").unwrap();
    assert_eq!(result.values, ["42"]);
    assert!(result.resources.work_units > result.statistics.instructions);
}

#[test]
fn native_internal_work_is_bounded_and_the_next_evaluation_can_run() {
    let iterations = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = iterations.clone();
    let function = NativeFunction::new(0, 0, move |context, _| {
        for _ in 0..1_000_000 {
            context.charge_work(1)?;
            observed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(vec![context.integer(42)?])
    })
    .unwrap();
    let library = NativeLibrary::new(
        "work probe",
        vec![1],
        BTreeMap::from([("spin".into(), function)]),
    )
    .unwrap();
    let mut machine = vm(ResourceLimits {
        work_units: 20_000,
        ..limits(32 << 20)
    });
    machine.add_native_library(library).unwrap();
    resource(
        machine
            .eval("(import (rnrs) (work probe)) (spin)")
            .unwrap_err(),
        "Work",
    );
    let count = iterations.load(std::sync::atomic::Ordering::Relaxed);
    assert!(count > 0 && count < 20_000, "iterations={count}");
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[test]
fn cancellation_precedes_native_work_and_allocation_failures() {
    let function = NativeFunction::new(0, 0, |context, _| {
        context
            .charge_work(ResourceLimits::default().work_units - context.resources().work_units)?;
        context.cancellation().cancel();
        assert_eq!(
            context.charge_work(u64::MAX).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        assert_eq!(
            context.reserve_allocation(u64::MAX).unwrap_err().kind,
            ErrorKind::Cancelled
        );
        context.charge_work(0)?;
        unreachable!()
    })
    .unwrap();
    let library = NativeLibrary::new(
        "cancel probe",
        vec![1],
        BTreeMap::from([("stop".into(), function)]),
    )
    .unwrap();
    let mut machine = vm(limits(32 << 20));
    machine.add_native_library(library).unwrap();
    assert_eq!(
        machine
            .eval("(import (rnrs) (cancel probe)) (stop)")
            .unwrap_err()
            .kind,
        ErrorKind::Cancelled
    );
}

#[cfg(feature = "std")]
#[test]
fn persistent_interaction_work_is_monotonic_and_exhaustion_is_terminal() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                work_units: 20_000,
                ..limits(32 << 20)
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let interaction = engine.interaction().unwrap();
    let mut previous = interaction.resources().unwrap().work_units;
    let mut failed = false;
    for _ in 0..10_000 {
        match interaction.evaluate("work-repl.ss", "(+ 1 2)") {
            Ok(_) => {
                let current = interaction.resources().unwrap().work_units;
                assert!(current > previous);
                previous = current;
            }
            Err(error) => {
                resource(error, "Work");
                failed = true;
                break;
            }
        }
    }
    assert!(failed);
    assert!(interaction.resources().unwrap().work_units <= 20_000);
    interaction.close().unwrap();
}

#[test]
fn policy_domains_and_disabled_snapshots() {
    assert_eq!(
        ResourceLimits {
            allocation_bytes: 100,
            source_bytes: 0,
            snapshot_bytes: 0,
            ..Default::default()
        }
        .work_units,
        1_000_000_000
    );
    for policy in [
        ResourceLimits {
            allocation_bytes: 0,
            source_bytes: 0,
            snapshot_bytes: 0,
            ..Default::default()
        },
        ResourceLimits {
            allocation_bytes: 10,
            source_bytes: 11,
            snapshot_bytes: 0,
            ..Default::default()
        },
        ResourceLimits {
            allocation_bytes: 10,
            source_bytes: 0,
            snapshot_bytes: 11,
            ..Default::default()
        },
        ResourceLimits {
            work_units: 0,
            ..Default::default()
        },
    ] {
        assert_eq!(policy.validate().unwrap_err().kind, ErrorKind::Range);
        assert!(
            Vm::new(Limits {
                resources: policy,
                ..Default::default()
            })
            .is_err()
        );
    }
    let mut machine = vm(ResourceLimits {
        snapshot_bytes: 0,
        ..Default::default()
    });
    resource(
        machine.eval("(call/cc (lambda (k) 42))").unwrap_err(),
        "snapshot",
    );
    assert_eq!(machine.resources().snapshot_bytes, 0);
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[test]
fn source_uses_utf8_and_explicit_library_inputs() {
    let library =
        "(library (l) (export value) (import (rnrs)) (define value \"\u{4e2d}\u{6587}\u{1f600}\"))";
    let program = "(import (rnrs) (l)) value";
    let bytes = (library.len() + program.len()) as u64;
    for source_bytes in [bytes, bytes - 1] {
        let policy = ResourceLimits {
            allocation_bytes: 8 << 20,
            source_bytes,
            snapshot_bytes: 1000,
            ..Default::default()
        };
        let mut machine = vm(policy);
        machine.add_library_source_named("l.sls", library).unwrap();
        let result = machine.eval_named("utf8.ss", program);
        if source_bytes == bytes {
            let result = result.unwrap();
            assert_eq!(result.resources.source_bytes, bytes);
            assert_eq!(result.values, ["\"\u{4e2d}\u{6587}\u{1f600}\""]);
        } else {
            resource(result.unwrap_err(), "Source");
        }
        bounded(machine.resources(), policy);
    }
}

#[test]
fn fresh_evaluations_reset_and_include_compilation_cost() {
    let mut machine = vm(limits(8 << 20));
    let first = machine.eval_named("same.ss", "(+ 40 2)").unwrap();
    let second = machine.eval_named("same.ss", "(+ 40 2)").unwrap();
    assert!(first.resources.allocation_bytes > 1000);
    assert_eq!(first.resources.source_bytes, 8);
    assert_eq!(first.resources, second.resources);
}

#[test]
fn discarded_allocations_are_not_refunded_by_gc() {
    let policy = limits(2 << 20);
    let mut machine = Vm::new(Limits {
        resources: policy,
        gc_interval: 16,
        ..Default::default()
    })
    .unwrap();
    resource(
        machine
            .eval("(import (rnrs)) (do ((i 0 (+ i 1))) ((= i 1000) 42) (make-bytevector 65536))")
            .unwrap_err(),
        "Allocation",
    );
    assert!(machine.statistics().collections > 0);
    bounded(machine.resources(), policy);
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[cfg(feature = "std")]
#[test]
fn retained_allocations_fail_before_the_host_heap() {
    let policy = limits(8 << 20);
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: policy,
            ..Default::default()
        },
        ..Default::default()
    });
    let fiber = engine.start_named("retained.ss", "(import (rnrs)) (let loop ((i 0) (kept '())) (if (= i 10000) i (loop (+ i 1) (cons (make-bytevector 262144) kept))))").unwrap();
    while !fiber.is_terminal() {
        let _ = fiber.run_slice(256);
    }
    assert_eq!(fiber.state(), parrot_scheme_rust::FiberState::Failed);
    let error = fiber.result().unwrap_err();
    assert_eq!(error.span.as_ref().unwrap().name, "retained.ss");
    resource(error, "Allocation");
    bounded(fiber.resources(), policy);
    assert!(fiber.statistics().instructions < 100000);
    assert!(fiber.cleanup_failures().is_empty());
    assert_eq!(
        engine.evaluate_named("next.ss", "42").unwrap().values,
        ["42"]
    );
}

#[test]
fn guard_cannot_swallow_resource_failure() {
    let mut machine = vm(limits(2 << 20));
    resource(machine.eval("(import (rnrs)) (guard (c (else (display 'caught))) (let loop () (make-bytevector 65536) (loop))) (display 'unexpected)").unwrap_err(), "Allocation");
    assert_eq!(machine.captured_output(), "");
}

#[test]
fn nested_eval_shares_the_outer_ledger() {
    let policy = limits(2 << 20);
    let mut machine = vm(policy);
    resource(machine.eval("(import (rnrs) (rnrs eval)) (define env (environment '(rnrs))) (do ((i 0 (+ i 1))) ((= i 1000) 42) (eval '(make-bytevector 65536) env))").unwrap_err(), "Allocation");
    bounded(machine.resources(), policy);
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[test]
fn macro_initializer_and_runtime_share_allocation_quota() {
    let mut machine = vm(limits(2 << 20));
    resource(machine.eval("(import (for (rnrs) run expand)) (define-syntax m (begin (let loop () (make-bytevector 65536) (loop)) (lambda (s) #'42))) (m)").unwrap_err(), "Allocation");
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[test]
fn native_observers_see_monotonic_macro_and_runtime_usage() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let seen = observed.clone();
    let observer = NativeFunction::new(0, 0, move |context, _| {
        seen.lock().unwrap().push(context.resources());
        Ok(vec![context.integer(42)?])
    })
    .unwrap();
    let library = NativeLibrary::new(
        "resource probe",
        vec![1],
        BTreeMap::from([("observe".into(), observer)]),
    )
    .unwrap();
    let mut machine = vm(limits(8 << 20));
    machine.add_native_library(library).unwrap();
    assert_eq!(machine.eval("(import (for (rnrs) run expand) (for (resource probe) run expand)) (define-syntax m (lambda (s) (observe) #'(observe))) (m)").unwrap().values, ["42"]);
    let observed = observed.lock().unwrap();
    assert_eq!(observed.len(), 2);
    assert!(observed[0].allocation_bytes > 0);
    assert!(observed[1].allocation_bytes > observed[0].allocation_bytes);
    assert_eq!(observed[0].source_bytes, observed[1].source_bytes);
}

#[cfg(feature = "std")]
#[test]
fn captures_consume_the_snapshot_domain() {
    let policy = ResourceLimits {
        snapshot_bytes: 4096,
        ..limits(8 << 20)
    };
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: policy,
            ..Default::default()
        },
        ..Default::default()
    });
    let fiber = engine.start_named("capture.ss", "(import (rnrs)) (let loop ((i 0) (kept '())) (if (= i 10000) i (loop (+ i 1) (cons (call/cc (lambda (k) k)) kept))))").unwrap();
    while !fiber.is_terminal() {
        let _ = fiber.run_slice(128);
    }
    resource(fiber.result().unwrap_err(), "snapshot");
    bounded(fiber.resources(), policy);
    assert!(fiber.resources().snapshot_bytes > 0);
    assert!(fiber.resources().allocation_bytes < policy.allocation_bytes);
}

#[test]
fn continuation_restore_is_also_charged() {
    let mut machine = vm(ResourceLimits {
        snapshot_bytes: 4096,
        ..limits(8 << 20)
    });
    resource(machine.eval("(import (rnrs)) (let ((k #f) (n 0)) (call/cc (lambda (c) (set! k c))) (set! n (+ n 1)) (if (< n 10000) (k #f) n))").unwrap_err(), "snapshot");
}

#[cfg(feature = "std")]
#[test]
fn interactions_do_not_reset_usage_on_each_input() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                source_bytes: 100,
                ..limits(8 << 20)
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let interaction = engine.interaction().unwrap();
    let mut accepted = 0;
    let mut previous = interaction.resources().unwrap().allocation_bytes;
    loop {
        match interaction.evaluate("repl", "42") {
            Ok(_) => {
                accepted += 1;
                let usage = interaction.resources().unwrap();
                assert!(usage.allocation_bytes > previous);
                previous = usage.allocation_bytes;
            }
            Err(error) => {
                resource(error, "Source");
                break;
            }
        }
    }
    assert_eq!(accepted, 50);
    bounded(
        interaction.resources().unwrap(),
        ResourceLimits {
            source_bytes: 100,
            ..limits(8 << 20)
        },
    );
}

#[cfg(feature = "std")]
#[test]
fn concurrent_fibers_have_independent_ledgers() {
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: ResourceLimits {
                snapshot_bytes: 0,
                ..limits(8 << 20)
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let first = engine.start("(call/cc (lambda (k) 42))").unwrap();
    let second = engine.start("42").unwrap();
    loop {
        match first.run_slice(16) {
            Err(error) => {
                resource(error, "snapshot");
                break;
            }
            Ok(state) => assert!(!state.is_terminal()),
        }
    }
    while !second.is_terminal() {
        second.run_slice(16).unwrap();
    }
    assert_eq!(second.result().unwrap().values, ["42"]);
    assert_eq!(second.resources().snapshot_bytes, 0);
}

#[test]
fn work_exhaustion_cannot_be_swallowed_by_guard() {
    let mut machine = vm(ResourceLimits {
        work_units: 20_000,
        ..limits(32 << 20)
    });
    resource(
        machine
            .eval("(import (rnrs)) (guard (c (else 'caught)) (let loop () (loop)))")
            .unwrap_err(),
        "Work",
    );
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[test]
fn unicode_results_are_preserved_with_workspace_budgeting() {
    let mut machine = vm(ResourceLimits {
        work_units: 1_000_000,
        ..limits(32 << 20)
    });
    assert_eq!(machine.eval("(import (rnrs)) (list (string-upcase \"Straße\") (string-foldcase \"Straße\") (string-normalize-nfd \"ä\"))").unwrap().values,
        ["(\"STRASSE\" \"strasse\" \"a\u{308}\")"]);
}

#[cfg(feature = "std")]
#[test]
fn allocation_failure_finalizes_an_aliased_host_channel_once_outside_the_vm_budget() {
    struct Host(Arc<AtomicUsize>);
    impl parrot_scheme_rust::HostIo for Host {
        fn read(&self, _: &mut [u8]) -> parrot_scheme_rust::HostIoResult<usize> {
            Ok(0)
        }
        fn write(
            &self,
            _: parrot_scheme_rust::HostStream,
            _: &[u8],
        ) -> parrot_scheme_rust::HostIoResult<()> {
            Ok(())
        }
        fn channel_identity(&self, _: parrot_scheme_rust::HostStream) -> u64 {
            7
        }
        fn flush(&self, _: parrot_scheme_rust::HostStream) -> parrot_scheme_rust::HostIoResult<()> {
            let mut independent = Vm::default();
            assert_eq!(
                independent
                    .eval("(string-length (make-string 1000 #\\a))")
                    .unwrap()
                    .values,
                ["1000"]
            );
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }
    let flushed = Arc::new(AtomicUsize::new(0));
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: limits(2 << 20),
            ..Default::default()
        },
        host_io: Some(Arc::new(Host(flushed.clone()))),
        ..Default::default()
    });
    resource(
        engine
            .evaluate_named(
                "cleanup.ss",
                "(import (rnrs)) (let loop ((i 0) (kept '())) (if (= i 10000) i (loop (+ i 1) (cons (make-bytevector 262144) kept))))",
            )
            .unwrap_err(),
        "Allocation",
    );
    assert_eq!(flushed.load(Ordering::SeqCst), 1);
    engine.close().unwrap();
    assert_eq!(flushed.load(Ordering::SeqCst), 1);
}

#[cfg(feature = "std")]
#[test]
fn executor_recovers_after_an_over_budget_task_with_a_fresh_ledger() {
    use parrot_scheme_rust::{AwaitError, SchemeExecutor};
    let executor = SchemeExecutor::new(
        EngineConfig {
            limits: Limits {
                resources: ResourceLimits {
                    snapshot_bytes: 0,
                    ..limits(8 << 20)
                },
                ..Default::default()
            },
            ..Default::default()
        },
        16,
        4,
        4096,
    )
    .unwrap();
    let failure = executor
        .submit("(call/cc (lambda (k) 42))")
        .unwrap()
        .wait(Duration::from_secs(5))
        .unwrap_err();
    match failure {
        AwaitError::Failure(error) => resource(error, "snapshot"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        executor
            .submit("42")
            .unwrap()
            .wait(Duration::from_secs(5))
            .unwrap()
            .values,
        ["42"]
    );
    executor.close();
    assert!(executor.await_termination(Duration::from_secs(5)).unwrap());
    assert!(executor.termination_failure().is_none());
}

#[cfg(feature = "std")]
#[test]
fn pending_retirement_does_not_inherit_the_evaluation_ledger() {
    let independent = Arc::new(Mutex::new(Vm::default()));
    let saved = Arc::new(Mutex::new(None));
    let observed = saved.clone();
    let closed = Arc::new(AtomicUsize::new(0));
    let count = closed.clone();
    let function = NativeFunction::asynchronous(0, 0, move |context, _| {
        let count = count.clone();
        let independent = independent.clone();
        let token = context.pending(
            Duration::from_secs(5),
            || Ok(()),
            move || {
                let mut independent = independent.lock().unwrap();
                let datum = parrot_scheme_rust::Datum::Bytevector(vec![0; 1000]);
                let value = independent.import_value(&datum, true)?;
                assert_eq!(independent.export_value(&value)?, datum);
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        *observed.lock().unwrap() = Some(token.clone());
        Ok(parrot_scheme_rust::HostOutcome::Pending(token))
    })
    .unwrap();
    let library = NativeLibrary::new(
        "resource pending",
        vec![1],
        BTreeMap::from([("wait".into(), function)]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: limits(2 << 20),
            ..Default::default()
        },
        native_libraries: vec![library],
        ..Default::default()
    });
    let fiber = engine
        .start("(import (rnrs) (resource pending)) (wait) 42")
        .unwrap();
    while fiber.state() == parrot_scheme_rust::FiberState::Ready {
        fiber.run_slice(128).unwrap();
    }
    assert_eq!(fiber.state(), parrot_scheme_rust::FiberState::Waiting);
    assert!(
        saved
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .succeed(vec![parrot_scheme_rust::Datum::Boolean(true)])
            .unwrap()
    );
    while !fiber.is_terminal() {
        fiber.run_slice(128).unwrap();
    }
    assert_eq!(fiber.result().unwrap().values, ["42"]);
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    fiber.close().unwrap();
    assert_eq!(closed.load(Ordering::SeqCst), 1);
}

#[cfg(feature = "std")]
#[test]
fn exhausted_allocation_preserves_failure_snapshot_and_interaction_state() {
    let policy = limits(2 << 20);
    let function = NativeFunction::new(0, 0, move |context, _| {
        let result = context.import(&parrot_scheme_rust::Datum::Boolean(true))?;
        context
            .reserve_allocation(policy.allocation_bytes - context.resources().allocation_bytes)?;
        Ok(vec![result])
    })
    .unwrap();
    let library = NativeLibrary::new(
        "resource drain",
        vec![1],
        BTreeMap::from([("drain".into(), function)]),
    )
    .unwrap();
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: policy,
            ..Default::default()
        },
        native_libraries: vec![library],
        ..Default::default()
    });
    let interaction = engine.interaction().unwrap();
    interaction
        .evaluate(
            "define",
            "(import (rnrs) (resource drain)) (define marker (list 1 2 3))",
        )
        .unwrap();
    resource(
        interaction
            .evaluate("debug-resource", "(drain)")
            .unwrap_err(),
        "Allocation",
    );
    assert_eq!(
        interaction.state().unwrap(),
        parrot_scheme_rust::FiberState::Failed
    );
    let snapshot = interaction.snapshot().unwrap();
    assert!(!snapshot.frames.is_empty());
    assert_eq!(
        interaction.resources().unwrap().allocation_bytes,
        policy.allocation_bytes
    );
    interaction.close().unwrap();
}

#[cfg(feature = "std")]
#[test]
fn exhausted_native_result_bundles_fail_for_zero_one_and_many_values() {
    fn drain(
        context: &mut parrot_scheme_rust::NativeContext<'_>,
        count: usize,
    ) -> parrot_scheme_rust::Result<Vec<parrot_scheme_rust::Root>> {
        let mut values = Vec::new();
        for _ in 0..count {
            values.push(context.import(&parrot_scheme_rust::Datum::Boolean(true))?);
        }
        context.reserve_allocation((2 << 20) - context.resources().allocation_bytes)?;
        Ok(values)
    }
    for mode in 0..3 {
        for count in [0, 1, 3] {
            let closed = Arc::new(AtomicUsize::new(0));
            let cleanup = closed.clone();
            let function = if mode == 0 {
                NativeFunction::new(0, 0, move |context, _| drain(context, count)).unwrap()
            } else {
                NativeFunction::asynchronous(0, 0, move |context, _| {
                    if mode == 1 {
                        return Ok(parrot_scheme_rust::HostOutcome::Done(drain(
                            context, count,
                        )?));
                    }
                    let cleanup = cleanup.clone();
                    let token = context.pending(
                        Duration::from_secs(5),
                        || Ok(()),
                        move || {
                            cleanup.fetch_add(1, Ordering::SeqCst);
                            Ok(())
                        },
                    )?;
                    assert!(token.succeed_values(drain(context, count)?)?);
                    Ok(parrot_scheme_rust::HostOutcome::Pending(token))
                })
                .unwrap()
            };
            let mut engine = Engine::new(EngineConfig {
                limits: Limits {
                    resources: limits(2 << 20),
                    ..Default::default()
                },
                native_libraries: vec![
                    NativeLibrary::new(
                        "resource bundle",
                        vec![1],
                        BTreeMap::from([("drain".into(), function)]),
                    )
                    .unwrap(),
                ],
                ..Default::default()
            });
            resource(
                engine
                    .evaluate_named(
                        "bundle.ss",
                        "(import (rnrs) (resource bundle)) (guard (c (else 'caught)) (drain))",
                    )
                    .unwrap_err(),
                "Allocation",
            );
            assert_eq!(closed.load(Ordering::SeqCst), usize::from(mode == 2));
            assert_eq!(engine.evaluate("42").unwrap().values, ["42"]);
            engine.close().unwrap();
        }
    }
}

#[test]
fn work_budget_is_shared_across_slices_and_resets_for_new_programs() {
    let mut machine = vm(ResourceLimits {
        work_units: 500,
        ..limits(8 << 20)
    });
    machine.start("(let loop () (loop))").unwrap();
    loop {
        if let Err(error) = machine.run_slice(16) {
            resource(error, "Work");
            break;
        }
    }
    assert_eq!(machine.resources().work_units, 500);
    assert_eq!(machine.eval("42").unwrap().values, ["42"]);
}

#[cfg(feature = "std")]
#[test]
fn sliced_runtime_eval_cannot_reset_work_and_has_clean_retirement() {
    let policy = ResourceLimits {
        work_units: 20_000,
        ..limits(32 << 20)
    };
    let mut engine = Engine::new(EngineConfig {
        limits: Limits {
            resources: policy,
            ..Default::default()
        },
        ..Default::default()
    });
    let fiber = engine.start_named("slices.ss", "(import (rnrs) (rnrs eval)) (let loop () (eval '(+ 1 2) (environment '(rnrs))) (loop))").unwrap();
    while !fiber.is_terminal() {
        let _ = fiber.run_slice(17);
    }
    resource(fiber.result().unwrap_err(), "Work");
    assert!(fiber.resources().work_units <= policy.work_units);
    assert!(fiber.statistics().instructions < 20_000);
    assert!(fiber.cleanup_failures().is_empty());
}

#[test]
fn excessive_shape_is_rejected_without_a_large_allocation() {
    for expression in [
        "(make-vector 100000)",
        "(make-string 100000)",
        "(make-bytevector 100000)",
    ] {
        let policy = limits(32768);
        let mut machine = vm(policy);
        resource(machine.eval(expression).unwrap_err(), "Allocation");
        assert!(machine.resources().allocation_bytes < 32768);
        bounded(machine.resources(), policy);
    }
}
