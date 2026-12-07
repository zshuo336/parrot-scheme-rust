#!/usr/bin/env python3
"""远端用真实分配器检查容器长度与单槽读取是否复制整个容器。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
PROBE = r'''
use parrot_scheme_rust::{Datum, Vm};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
struct Tracked;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static MAXIMUM: AtomicUsize = AtomicUsize::new(0);
fn observe(size: usize) {
    if ACTIVE.load(Ordering::Relaxed) { MAXIMUM.fetch_max(size, Ordering::Relaxed); }
}
unsafe impl GlobalAlloc for Tracked {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, value: *mut u8, layout: Layout) { unsafe { System.dealloc(value, layout) } }
    unsafe fn realloc(&self, value: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        observe(size);
        unsafe { System.realloc(value, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Tracked = Tracked;
fn main() {
    for size in [1024, 262144] {
        let mut vm = Vm::default();
        vm.register("probe-start", |_| {
            MAXIMUM.store(0, Ordering::Relaxed);
            ACTIVE.store(true, Ordering::Relaxed);
            Ok(Datum::Boolean(true))
        }).unwrap();
        vm.register("probe-stop", |_| {
            ACTIVE.store(false, Ordering::Relaxed);
            Ok(Datum::Boolean(true))
        }).unwrap();
        vm.eval(&format!("(import (rnrs)) (define v (make-vector {size} #f)) (define s (make-string {size} #\\a)) (define b (make-bytevector {size} 0)) 42")).unwrap();
        vm.collect_garbage();
        for (label, source, expected) in [
            ("vector-length", "(vector-length v)", size.to_string()),
            ("vector-ref", "(vector-ref v 0)", "#f".into()),
            ("string-length", "(string-length s)", size.to_string()),
            ("string-ref", "(string-ref s 0)", "#\\x61".into()),
            ("bytevector-length", "(bytevector-length b)", size.to_string()),
            ("bytevector-u8-ref", "(bytevector-u8-ref b 0)", "0".into()),
            ("bytevector-s8-ref", "(bytevector-s8-ref b 0)", "0".into()),
            ("bytevector-u64-ref", "(bytevector-u64-ref b 0 (endianness big))", "0".into()),
            ("bytevector-u64-native-ref", "(bytevector-u64-native-ref b 0)", "0".into()),
            ("bytevector-uint-ref", "(bytevector-uint-ref b 0 (endianness big) 8)", "0".into()),
            ("bytevector-ieee-single-ref", "(bytevector-ieee-single-ref b 0 (endianness big))", "0.0".into()),
            ("bytevector-ieee-double-native-ref", "(bytevector-ieee-double-native-ref b 0)", "0.0".into()),
        ] {
            let result = vm.eval(&format!("(begin (probe-start) (let ((x {source})) (probe-stop) x))"));
            ACTIVE.store(false, Ordering::Relaxed);
            let maximum = MAXIMUM.load(Ordering::Relaxed);
            assert_eq!(result.unwrap().values, [expected], "{label}");
            println!("{label}\t{size}\t{maximum}");
        }
    }
}
'''


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/scalar-access-review' / target.stem
    (output / 'src').mkdir(parents=True, exist_ok=False)
    (output / 'src/main.rs').write_text(PROBE)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-scalar-access-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    before = source_digests()
    manifest = str(output / 'Cargo.toml')
    steps = []
    for command in [
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
        [str(ROOT / '.env/target/release/scheme-scalar-access-review')],
    ]:
        run = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=300)
        steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    samples = []
    if len(steps) == 3 and steps[-1]['exit_code'] == 0:
        for line in steps[-1]['stdout'].splitlines():
            name, size, maximum = line.split('\t')
            samples.append({'name': name, 'size': int(size), 'max_allocation_bytes': int(maximum),
                            'passed': int(maximum) < 65536})
    unchanged = before == source_digests()
    success = len(samples) == 24 and all(sample['passed'] for sample in samples) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(samples),
              'passed': sum(sample['passed'] for sample in samples), 'samples': samples, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged, 'execution': context(),
              'probe_sha256': hashlib.sha256(PROBE.encode()).hexdigest(),
              'scope': '真实System代理分配器测量1024/262144元素容器上的12种长度和单槽读取，原生回调界定实际读取及调用返回窗口，排除编译及最终GC；窗口内最大单次分配须小于65536字节，每次同时核对标准返回值。此测量检查整容器复制，不证明所有分配已计费或OOM可恢复。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'samples']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
