use parrot_scheme_rust::{Datum, ErrorKind, Number, Vm};
use std::time::{Duration, Instant};

fn check(vm: &mut Vm, name: &str, source: &str, expected: &str) {
    let result = vm.eval_named(name, source).unwrap();
    assert_eq!(result.values, [expected], "{name}");
    assert!(result.output.is_empty(), "{name}: unexpected output");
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
    let mut vm = Vm::default();
    let closure = vm
        .eval_named(
            "retained-factory.ss",
            "(let ((x 40)) (lambda () (lambda () (+ x 2))))",
        )
        .unwrap()
        .objects
        .remove(0);
    let continuation = vm
        .eval_named("retained-continuation.ss", "(call/cc (lambda (k) k))")
        .unwrap()
        .objects
        .remove(0);
    let mut round = 0usize;
    let mut baseline = None;
    loop {
        let source = format!("((lambda (x) (+ x 1)) {round})");
        check(&mut vm, "replacement.ss", &source, &(round + 1).to_string());
        check(
            &mut vm,
            "hygiene.ss",
            "(let ((x 41)) (let-syntax ((next (syntax-rules () ((_ y) (+ y 1))))) (next x)))",
            "42",
        );
        check(
            &mut vm,
            "cyclic-retirement.ss",
            "(let ((v (make-vector 32 #f))) (vector-set! v 31 v) (vector-length v))",
            "32",
        );
        let child = vm.call_value(&closure, &[]).unwrap().objects.remove(0);
        assert_eq!(vm.call_value(&child, &[]).unwrap().values, ["42"]);
        drop(child);
        let argument = vm
            .import_value(&Datum::Number(Number::integer(42)), false)
            .unwrap();
        assert_eq!(
            vm.call_value(&continuation, &[argument]).unwrap().values,
            ["42"]
        );
        let failure = vm.eval_named("failing.ss", "(car 1)").unwrap_err();
        assert_eq!(failure.kind, ErrorKind::Type);
        assert_eq!(failure.span.as_ref().unwrap().name, "failing.ss");
        drop(failure);
        check(&mut vm, "recovered.ss", "(+ 40 2)", "42");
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
            // 固定形状工作负载在预热后不应持续保留每一代编译结果。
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
    drop(closure);
    drop(continuation);
    check(&mut vm, "retired.ss", "42", "42");
    vm.collect_garbage();
    println!("complete\t{round}\t{}", started.elapsed().as_millis());
}
