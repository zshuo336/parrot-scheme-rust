use parrot_scheme_rust::{
    Cancellation, Clock, Datum, Error, ErrorKind, HostOutcome, NativeFunction, NativeLibrary,
    Number, PendingState, PendingToken, RunState, Vm,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
struct ManualClock(AtomicU64);
impl Clock for ManualClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

fn integer(n: i64) -> Datum {
    Datum::Number(Number::integer(n))
}

fn finish(vm: &mut Vm) -> Result<Vec<String>, Error> {
    loop {
        match vm.run_slice(64)? {
            RunState::Yielded => (),
            RunState::Complete(result) => return Ok(result.values),
            RunState::Waiting { .. } => panic!("operation did not become ready"),
        }
    }
}

fn resident_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<u64>()
        .unwrap()
        * 1024
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let minimum_rounds: usize = args[1].parse().unwrap();
    let minimum_duration = Duration::from_secs(args[2].parse().unwrap());
    let started = Instant::now();
    let owner = std::thread::current().id();
    let cancels = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let (cancel_count, close_count) = (cancels.clone(), closes.clone());
    let function = NativeFunction::asynchronous(0, 0, move |context, _| {
        let (cancel_count, close_count) = (cancel_count.clone(), close_count.clone());
        let token = context.pending(
            Duration::from_nanos(10),
            move || {
                assert_eq!(std::thread::current().id(), owner);
                cancel_count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            move || {
                assert_eq!(std::thread::current().id(), owner);
                close_count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
        )?;
        Ok(HostOutcome::Pending(token))
    })
    .unwrap();
    let mut vm = Vm::default();
    let clock = Arc::<ManualClock>::default();
    vm.set_clock(clock.clone()).unwrap();
    vm.add_native_library(
        NativeLibrary::new(
            "parrot soak",
            vec![1],
            BTreeMap::from([("await".into(), function)]),
        )
        .unwrap(),
    )
    .unwrap();

    let (jobs, receiver) = mpsc::sync_channel::<(PendingToken, bool)>(1);
    let (acknowledge, acknowledgements) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        while let Ok((token, success)) = receiver.recv() {
            let accepted = if success {
                token.succeed(vec![integer(2)]).unwrap()
            } else {
                token.fail(Error::new(ErrorKind::Host, "soak host failure"))
            };
            acknowledge.send(accepted).unwrap();
        }
    });

    let mut retired = VecDeque::<PendingToken>::new();
    let mut previous_operation = None;
    let mut baseline = None;
    let mut round = 0usize;
    loop {
        for mode in 0..4 {
            vm.start_named(
                "asynchronous.ss",
                "(import (rnrs) (parrot soak)) (+ 40 (await))",
            )
            .unwrap();
            loop {
                match vm.run_slice(64).unwrap() {
                    RunState::Yielded => (),
                    RunState::Waiting { .. } => break,
                    RunState::Complete(_) => panic!("await did not suspend"),
                }
            }
            let token = vm.pending_operation().unwrap();
            if let Some(previous) = previous_operation {
                assert!(token.operation_id() > previous);
            }
            previous_operation = Some(token.operation_id());
            for old in &retired {
                let rejected = old.rejected_completions();
                assert!(!old.succeed(vec![integer(99)]).unwrap());
                assert_eq!(old.rejected_completions(), rejected + 1);
                assert_eq!(token.state(), PendingState::Pending);
            }
            match mode {
                0 | 1 => {
                    jobs.send((token.clone(), mode == 0)).unwrap();
                    assert!(
                        acknowledgements
                            .recv_timeout(Duration::from_secs(10))
                            .unwrap()
                    );
                    // 回调线程发布完成，所有者尚未执行清理。
                    assert!(!token.is_retired());
                    assert_eq!(closes.load(Ordering::SeqCst), round * 4 + mode);
                }
                2 => {
                    clock.0.fetch_add(10, Ordering::SeqCst);
                }
                3 => vm.cancel(),
                _ => unreachable!(),
            }
            let result = finish(&mut vm);
            match mode {
                0 => assert_eq!(result.unwrap(), ["42"]),
                1 => assert_eq!(result.unwrap_err().kind, ErrorKind::Host),
                2 => assert_eq!(result.unwrap_err().kind, ErrorKind::HostTimeout),
                3 => assert_eq!(result.unwrap_err().kind, ErrorKind::Cancelled),
                _ => unreachable!(),
            }
            assert!(token.is_retired());
            assert_eq!(closes.load(Ordering::SeqCst), round * 4 + mode + 1);
            let expected_cancels = round * 2 + usize::from(mode >= 2) + usize::from(mode >= 3);
            assert_eq!(cancels.load(Ordering::SeqCst), expected_cancels);
            assert!(!token.succeed(vec![integer(99)]).unwrap());
            assert!(!token.fail(Error::new(ErrorKind::Host, "late failure")));
            vm.set_cancellation(Cancellation::default()).unwrap();
            assert_eq!(vm.eval("(+ 40 2)").unwrap().values, ["42"]);
            retired.push_back(token);
            if retired.len() > 16 {
                retired.pop_front();
            }
        }
        round += 1;
        if round % 128 == 0 {
            vm.collect_garbage();
            let stats = vm.statistics();
            let observed = (
                stats.heap_objects,
                stats.heap_bytes,
                stats.code_slots,
                stats.code_functions,
                stats.code_instructions,
            );
            if let Some((objects, bytes, slots, functions, instructions)) = baseline {
                assert!(
                    observed.0 <= objects + 32,
                    "live object drift: {observed:?}"
                );
                assert!(
                    observed.1 <= bytes + 16384,
                    "managed byte drift: {observed:?}"
                );
                assert!(observed.2 <= slots + 16, "code slot drift: {observed:?}");
                assert!(observed.3 <= functions + 16, "function drift: {observed:?}");
                assert!(
                    observed.4 <= instructions + 128,
                    "instruction drift: {observed:?}"
                );
            } else {
                baseline = Some(observed);
            }
            println!(
                "sample\t{round}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                started.elapsed().as_millis(),
                stats.heap_objects,
                stats.heap_bytes,
                stats.code_slots,
                stats.code_functions,
                stats.code_instructions,
                stats.collections,
                resident_bytes()
            );
        }
        if round >= minimum_rounds && started.elapsed() >= minimum_duration {
            break;
        }
    }
    assert_eq!(cancels.load(Ordering::SeqCst), round * 2);
    assert_eq!(closes.load(Ordering::SeqCst), round * 4);
    drop(retired);
    drop(jobs);
    worker.join().unwrap();
    vm.collect_garbage();
    assert_eq!(vm.eval("42").unwrap().values, ["42"]);
    println!("complete\t{round}\t{}", started.elapsed().as_millis());
}
