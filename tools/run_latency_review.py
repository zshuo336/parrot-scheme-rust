#!/usr/bin/env python3
"""远端测量公开API的取消、时间片及GC耗时；不推导目标设备硬实时保证。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess

from evidence_context import context
from host_sdk_consumer import configure_consumer
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
PROBE = r'''
use parrot_scheme_rust::{Cancellation, DatumReader, ErrorKind, Limits, RunState, Vm};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

fn cancelled(phase: &str, round: usize) {
    let token = Cancellation::default();
    let mut vm = Vm::default();
    vm.set_cancellation(token.clone()).unwrap();
    let source = match phase {
        "reader_source_identity" => format!(";{}\n42", "x".repeat(900_000)),
        "start_parse_expand_compile" => format!("(begin {}42)", "(+ 1 2) ".repeat(10_000)),
        "runtime_decimal" => "(let loop () (number->string 1.2345678901234567) (loop))".into(),
        _ => "(let loop ((n 0)) (loop (+ n 1)))".into(),
    };
    if phase.starts_with("runtime_") { vm.start(&source).unwrap(); }
    let barrier = Arc::new(Barrier::new(2));
    let request = Arc::new(Mutex::new(None));
    let worker_barrier = barrier.clone();
    let worker_request = request.clone();
    let worker_token = token.clone();
    let worker = std::thread::spawn(move || {
        worker_barrier.wait();
        std::thread::sleep(Duration::from_millis(2));
        let mut requested = worker_request.lock().unwrap();
        *requested = Some(Instant::now());
        worker_token.cancel();
    });
    barrier.wait();
    let result = if phase == "reader_source_identity" {
        DatumReader::with_cancellation("latency.ss", &source, Limits::default(), token)
            .and_then(|mut reader| reader.read_all()).map(|_| ())
    } else if phase == "start_parse_expand_compile" {
        vm.start(&source)
    } else {
        loop {
            match vm.run_slice(128) {
                Ok(RunState::Yielded) => (),
                Ok(_) => break Ok(()),
                Err(error) => break Err(error),
            }
        }
    };
    let finished = Instant::now();
    worker.join().unwrap();
    let requested = request.lock().unwrap().unwrap();
    let after_request = finished >= requested;
    let latency = finished.saturating_duration_since(requested).as_nanos();
    let code = result.as_ref().err().map(|e| e.kind.code()).unwrap_or("completed");
    let was_cancelled = matches!(result, Err(ref error) if error.kind == ErrorKind::Cancelled);
    let recovered = vm.set_cancellation(Cancellation::default()).is_ok()
        && vm.eval("42").is_ok_and(|result| result.values == ["42"]);
    println!("cancel\t{phase}\t{round}\t{latency}\t{code}\t{}", was_cancelled && after_request && recovered);
}

fn samples(round: usize) {
    let mut vm = Vm::default();
    vm.start("(let loop ((n 10000)) (if (= n 0) 42 (loop (- n 1))))").unwrap();
    let mut samples = Vec::new();
    loop {
        let start = Instant::now();
        let state = vm.run_slice(64).unwrap();
        samples.push(start.elapsed().as_nanos());
        match state {
            RunState::Yielded => (),
            RunState::Complete(result) => { assert_eq!(result.values, ["42"]); break; }
            _ => panic!("unexpected asynchronous operation"),
        }
    }
    println!("slice-count\t{round}\t{}", samples.len());
    for (index, ns) in samples.into_iter().enumerate() {
        println!("slice\t64-instructions\t{round}:{index}\t{ns}\tok\ttrue");
    }
    vm.eval("(define held (let loop ((n 10000) (x '())) (if (= n 0) x (loop (- n 1) (cons n x)))))").unwrap();
    for live in [true, false] {
        if !live { vm.eval("(set! held #f)").unwrap(); }
        let start = Instant::now();
        vm.try_collect_garbage().unwrap();
        let ns = start.elapsed().as_nanos();
        if live {
            assert_eq!(vm.eval("(list (length held) (car held) (list-ref held 9999))").unwrap().values, ["(10000 1 10000)"]);
        } else {
            assert_eq!(vm.eval("held").unwrap().values, ["#f"]);
        }
        println!("gc\t{}\t{round}\t{ns}\tok\ttrue", if live {"10000-live-pairs"} else {"retired-pairs"});
    }
}

fn main() {
    let rounds: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    for round in 0..rounds {
        for phase in ["reader_source_identity", "start_parse_expand_compile", "runtime_tail", "runtime_decimal"] {
            cancelled(phase, round);
        }
        samples(round);
    }
}
'''


def parse_samples(stdout, rounds):
    lines = iter(stdout.splitlines())
    samples = []

    def take_sample(kind, phase, index, code):
        fields = next(lines, "").split("\t")
        if (len(fields) != 6 or fields[:3] != [kind, phase, index]
                or fields[4:] != [code, "true"] or not fields[3].isascii() or not fields[3].isdecimal()):
            raise ValueError(f"样本缺失或无效：{kind} {phase} {index}")
        samples.append(dict(kind=kind, phase=phase, index=index, nanoseconds=int(fields[3]),
                            code=code, passed=True))

    for number in range(rounds):
        index = str(number)
        for phase in ("reader_source_identity", "start_parse_expand_compile", "runtime_tail", "runtime_decimal"):
            take_sample("cancel", phase, index, "cancelled")
        count = next(lines, "").split("\t")
        if (len(count) != 3 or count[:2] != ["slice-count", index] or not count[2].isascii()
                or not count[2].isdecimal() or int(count[2]) < 1):
            raise ValueError(f"第 {number} 轮缺少有效时间片数")
        for seq in range(int(count[2])):
            take_sample("slice", "64-instructions", f"{number}:{seq}", "ok")
        for phase in ("10000-live-pairs", "retired-pairs"):
            take_sample("gc", phase, index, "ok")
    if next(lines, None) is not None:
        raise ValueError("实际样本多于计划轮数")
    return samples


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--rounds', type=int, default=16)
    args = parser.parse_args()
    if not 2 <= args.rounds <= 1024:
        parser.error('rounds需为2..1024')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/latency-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    (output / 'src').mkdir()
    (output / 'src/main.rs').write_text(PROBE)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-latency-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    configure_consumer(ROOT, output)
    sources = source_digests()
    load_before = os.getloadavg()
    steps = []
    cargo_target = output / 'target'
    binary = cargo_target / 'release/scheme-latency-review'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(cargo_target))
    binary_hash = None
    trace_error = None

    def run(command, timeout):
        process = subprocess.Popen(command, cwd=output, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                   text=True, start_new_session=True, env=environment)
        timed_out = False
        try:
            stdout, stderr = process.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            stdout, stderr = process.communicate()
            timed_out = True
        step = {'command': command, 'exit_code': 124 if timed_out else process.returncode,
                'timed_out': timed_out, 'stdout': stdout, 'stderr': stderr}
        steps.append(step)
        return step

    samples = []
    manifest = str(output / 'Cargo.toml')
    locked = run(['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest], 60)
    if locked['exit_code'] == 0:
        build = run(['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest], 300)
        if build['exit_code'] == 0:
            binary_hash = hashlib.sha256(binary.read_bytes()).hexdigest()
            execution = run([str(binary), str(args.rounds)], 300)
            try:
                samples = parse_samples(execution['stdout'], args.rounds)
            except ValueError as error:
                trace_error = str(error)
    summary = {}
    for phase in sorted({sample['phase'] for sample in samples}):
        values = sorted(sample['nanoseconds'] for sample in samples if sample['phase'] == phase)
        summary[phase] = {'samples': len(values), 'min_ns': min(values), 'median_ns': values[len(values) // 2],
                          'p95_ns': values[min(len(values) - 1, (len(values) * 95 + 99) // 100 - 1)],
                          'max_ns': max(values)}
    unchanged = sources == source_digests()
    cancel_count = sum(sample['kind'] == 'cancel' for sample in samples)
    success = (all(step['exit_code'] == 0 for step in steps) and len(steps) == 3
               and trace_error is None and binary_hash == hashlib.sha256(binary.read_bytes()).hexdigest()
               and cancel_count == args.rounds * 4 and len(summary) == 7 and unchanged)
    report = {'schema_version': 1, 'success': success, 'tests': cancel_count + args.rounds * 3,
              'rounds': args.rounds, 'summary': summary, 'samples': samples, 'steps': steps,
              'source_digests': sources, 'source_unchanged': unchanged, 'execution': context(),
              'probe_sha256': hashlib.sha256(PROBE.encode()).hexdigest(),
              'binary': str(binary.relative_to(ROOT)), 'binary_sha256': binary_hash,
              'trace_error': trace_error,
              'driver_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'load_average_before': load_before, 'load_average_after': os.getloadavg(),
              'scope': '远端Linux release候选公开API的取消及恢复、64指令时间片和万对存活/退休GC测量；请求前后时间与样本完整保留。通过仅表示这些功能及采样执行成功，没有最大时延合格阈值，不证明编译阶段独立分片、原生调用可抢占、MCU/RK3576或硬实时。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'rounds', 'tests', 'summary']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
