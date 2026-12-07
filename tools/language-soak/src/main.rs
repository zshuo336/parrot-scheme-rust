//! Linux 离线 SDK 消费者，重放 LanguageSoak 的完整混合负载。
use parrot_scheme_rust::*;
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
    mpsc,
};
use std::time::{Duration, Instant};

const MIB: usize = 1 << 20;
const WAIT: Duration = Duration::from_secs(5);
const PROGRAM: &str = include_str!("../fixtures/PROGRAM");
const LIBRARY: &str = include_str!("../fixtures/LIBRARY");
const EXPECTED: &str = include_str!("../fixtures/EXPECTED");
const ALLOCATION: &str = include_str!("../fixtures/ALLOCATION");
const LOOP: &str = include_str!("../fixtures/LOOP");
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;
fn add(bytes: usize) {
    let n = LIVE.fetch_add(bytes, SeqCst) + bytes;
    PEAK.fetch_max(n, SeqCst);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            add(layout.size())
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), SeqCst);
        unsafe { System.dealloc(p, layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(p, old, size) };
        if !result.is_null() {
            if size >= old.size() {
                add(size - old.size())
            } else {
                LIVE.fetch_sub(old.size() - size, SeqCst);
            }
        }
        result
    }
}
#[derive(Default)]
struct Counts {
    ops: u64,
    summed: u128,
    worst: u128,
    evaluated: u64,
    slices: u64,
    cancels: u64,
    failures: u64,
    retired: u64,
    jobs: u64,
}
struct Probe {
    counts: Counts,
    histogram: [u64; 64],
}
impl Probe {
    fn timed(&mut self, body: impl FnOnce(&mut Self)) {
        let since = Instant::now();
        body(self);
        let elapsed = since.elapsed();
        assert!(elapsed <= WAIT, "operation exceeded 5s: {elapsed:?}");
        let ns = elapsed.as_nanos();
        self.histogram[(64 - (ns as u64).leading_zeros()) as usize] += 1;
        self.counts.ops += 1;
        self.counts.summed += ns;
        self.counts.worst = self.counts.worst.max(ns);
    }
    fn value(&mut self, result: Evaluation, expected: &str) {
        assert_eq!(
            result.printed_values().collect::<Result<Vec<_>>>().unwrap(),
            [expected]
        );
        assert_eq!(result.exit_status, None);
        self.counts.evaluated += 1;
    }
    fn config() -> EngineConfig {
        let resources = ResourceLimits {
            allocation_bytes: 8 << 20,
            source_bytes: 1 << 20,
            snapshot_bytes: 1 << 20,
            work_units: 10_000_000,
        };
        EngineConfig {
            limits: Limits {
                resources,
                ..Limits::default()
            },
            ..EngineConfig::default()
        }
    }
    fn executor(&mut self) {
        let executor = SchemeExecutor::new(Self::config(), 8, 4, 31).unwrap();
        let jobs: Vec<_> = (0..4)
            .map(|_| executor.submit("(+ 40 2)").unwrap())
            .collect();
        for job in jobs {
            self.value(job.wait(WAIT).unwrap(), "42");
            self.counts.jobs += 1;
        }
        let (entered, owner) = mpsc::channel();
        let (release, paused) = mpsc::channel();
        let cancel = executor
            .submit_with(
                LOOP,
                31,
                vec!["queued-cancel.ss".into()],
                Some(Box::new(move |_| {
                    entered.send(()).unwrap();
                    paused.recv_timeout(WAIT).unwrap();
                    Ok(Box::new(|_| Ok(())))
                })),
            )
            .unwrap();
        owner.recv_timeout(WAIT).unwrap();
        assert!(cancel.cancel());
        release.send(()).unwrap();
        match cancel.wait(WAIT) {
            Err(AwaitError::Cancelled) => (),
            Err(AwaitError::Failure(err)) => assert_eq!(err.kind, ErrorKind::Cancelled),
            other => panic!("unexpected outcome {other:?}"),
        }
        self.value(executor.submit("42").unwrap().wait(WAIT).unwrap(), "42");
        self.counts.jobs += 1;
        executor.close();
        assert!(executor.await_termination(WAIT).unwrap());
        assert!(executor.termination_failure().is_none());
    }
    fn cycle(&mut self, index: u64) {
        let retired = Arc::new(AtomicUsize::new(0));
        let on_close = retired.clone();
        let wait = NativeFunction::asynchronous(0, 0, move |cx, _| {
            let count = on_close.clone();
            Ok(HostOutcome::Pending(cx.pending(
                WAIT,
                || Ok(()),
                move || {
                    count.fetch_add(1, SeqCst);
                    Ok(())
                },
            )?))
        })
        .unwrap();
        let library = NativeLibrary::new(
            "soak async",
            vec![1],
            BTreeMap::from([("wait".into(), wait)]),
        )
        .unwrap();
        let mut engine = Engine::new(EngineConfig {
            named_library_sources: vec![("counter.sls".into(), LIBRARY.into())],
            native_libraries: vec![library],
            ..Self::config()
        });
        self.timed(|s| {
            s.value(
                engine
                    .evaluate_named(&format!("mixed-{index}.ss"), PROGRAM)
                    .unwrap(),
                EXPECTED,
            )
        });
        {
            let repl = engine.interaction().unwrap();
            repl.evaluate(
                "define.ss",
                "(define n 0) (define (bump!) (set! n (+ n 1)) n)",
            )
            .unwrap();
            for i in 1..=10 {
                self.timed(|s| {
                    s.value(
                        repl.evaluate("persistent.ss", "(bump!)").unwrap(),
                        &i.to_string(),
                    )
                });
            }
            repl.close().unwrap();
        }
        self.timed(|s| {
            let fibers: Vec<_> = (0..4)
                .map(|_| {
                    engine
                        .start_named(
                            "slice.ss",
                            "(let loop ((n 100) (s 0)) (if (= n 0) s (loop (- n 1) (+ n s))))",
                        )
                        .unwrap()
                })
                .collect();
            while fibers.iter().any(|f| !f.is_terminal()) {
                for f in &fibers {
                    if !f.is_terminal() {
                        f.run_slice(31).unwrap();
                        s.counts.slices += 1;
                    }
                }
            }
            for f in fibers {
                let result = f.result().unwrap();
                assert!(result.statistics.max_frames <= 4);
                s.value(result, "5050");
                f.close().unwrap();
            }
        });
        self.timed(|s| {
            {
                let fiber = engine.start_named("cancel.ss", LOOP).unwrap();
                fiber.run_slice(31).unwrap();
                fiber.cancel();
                while !fiber.is_terminal() {
                    if let Err(err) = fiber.run_slice(31) {
                        assert_eq!(err.kind, ErrorKind::Cancelled);
                    }
                }
                assert_eq!(fiber.state(), FiberState::Cancelled);
                s.counts.cancels += 1;
                fiber.close().unwrap();
            }
            s.value(
                engine.evaluate_named("after-cancel.ss", "42").unwrap(),
                "42",
            );
        });
        self.timed(|s| {
            assert_eq!(
                engine
                    .evaluate_named("allocation.ss", ALLOCATION)
                    .unwrap_err()
                    .kind,
                ErrorKind::Resource
            );
            s.counts.failures += 1;
            s.value(
                engine.evaluate_named("after-resource.ss", "42").unwrap(),
                "42",
            );
        });
        self.timed(|s| {
            let fiber = engine
                .start_named(
                    "async.ss",
                    "(import (rnrs) (soak async)) (call-with-values (lambda () (wait)) +)",
                )
                .unwrap();
            while fiber.state() == FiberState::Ready {
                fiber.run_slice(31).unwrap();
            }
            assert_eq!(fiber.state(), FiberState::Waiting);
            let token = fiber.pending_operation().unwrap();
            assert!(
                token
                    .succeed(vec![
                        Datum::Number(Number::integer(20)),
                        Datum::Number(Number::integer(22))
                    ])
                    .unwrap()
            );
            assert!(!token.succeed(vec![Datum::Boolean(false)]).unwrap());
            while !fiber.is_terminal() {
                fiber.run_slice(31).unwrap();
            }
            s.value(fiber.result().unwrap(), "42");
            assert!(token.is_retired());
            assert_eq!(retired.load(SeqCst), 1);
            assert!(!token.succeed(vec![Datum::Boolean(false)]).unwrap());
            s.counts.retired += 1;
            fiber.close().unwrap();
        });
        if index % 25 == 0 {
            self.executor();
        }
        engine.close().unwrap();
    }
}
fn entries(directory: &str) -> usize {
    std::fs::read_dir(directory).unwrap().count()
}
fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let [seconds, minimum] = args.as_slice() else {
        panic!("expected seconds and minimum cycles")
    };
    assert!((1..=7200).contains(seconds) && *minimum >= 1);
    let mut test = Probe {
        counts: Counts::default(),
        histogram: [0; 64],
    };
    for i in 0..100 {
        test.cycle(i);
    }
    let files = entries("/proc/self/fd");
    let threads = entries("/proc/self/task");
    let base = LIVE.load(SeqCst);
    let mut tail = Vec::with_capacity(6);
    let started = Instant::now();
    let mut next = Duration::ZERO;
    let mut cycles = 0;
    let mut max_live = base;
    while started.elapsed().as_secs() < *seconds || cycles < *minimum {
        test.cycle(cycles);
        cycles += 1;
        if started.elapsed() >= next {
            let live = LIVE.load(SeqCst);
            let descriptors = entries("/proc/self/fd");
            let tasks = entries("/proc/self/task");
            max_live = max_live.max(live);
            assert!(live <= 48 * MIB && descriptors <= files + 16 && tasks <= threads + 4);
            if tail.len() == 5 {
                tail.remove(0);
            }
            tail.push(live);
            println!(
                "{}",
                json!({"event":"sample","cycles":cycles,"elapsed_ns":started.elapsed().as_nanos() as u64,
                "live_heap_bytes":live,"file_descriptors":descriptors,"threads":tasks,
                "evaluations":test.counts.evaluated,"async_retired":test.counts.retired,
                "cancellations":test.counts.cancels,"resource_failures":test.counts.failures,
                "executor_jobs":test.counts.jobs})
            );
            next = started.elapsed() + Duration::from_secs(10);
        }
    }
    let elapsed = started.elapsed();
    let last = LIVE.load(SeqCst);
    tail.push(last);
    tail.sort_unstable();
    let median = tail[tail.len() / 2];
    let c = &test.counts;
    let rank = c.ops * 95;
    let mut seen = 0;
    let bucket = test
        .histogram
        .iter()
        .position(|n| {
            seen += n;
            seen * 100 >= rank
        })
        .unwrap();
    let valid = cycles as f64 / elapsed.as_secs_f64() >= 5.
        && median <= base + 8 * MIB
        && PEAK.load(SeqCst) <= 64 * MIB;
    println!(
        "{}",
        json!({"event":"complete","passed":valid,"cycles":cycles,"warmup_cycles":100,"elapsed_ns":elapsed.as_nanos() as u64,
        "operations":c.ops,"evaluations":c.evaluated,"slices":c.slices,"cancellations":c.cancels,"resource_failures":c.failures,
        "async_retired":c.retired,"executor_jobs":c.jobs,"latency_total_ns":c.summed as u64,"latency_max_ns":c.worst as u64,
        "latency_p95_upper_ns":1u64<<bucket,"baseline_live_heap_bytes":base,"max_sampled_live_heap_bytes":max_live,
        "tail_median_live_heap_bytes":median,"final_live_heap_bytes":last,"peak_allocator_bytes":PEAK.load(SeqCst),"final_file_descriptors":entries("/proc/self/fd")})
    );
    assert!(valid, "throughput or allocator limits exceeded");
}
