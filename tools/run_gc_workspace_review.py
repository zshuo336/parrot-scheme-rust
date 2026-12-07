#!/usr/bin/env python3
"""远端以真实分配器测量宽向量标记工作区，同时验证共享、环及闭包保活。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from host_sdk_consumer import configure_consumer, resolved_manifests
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
PROBE = r'''
use parrot_scheme_rust::Vm;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
struct Tracked;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static MAXIMUM: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);
fn observe(size: usize) {
    if ACTIVE.load(Ordering::Relaxed) {
        MAXIMUM.fetch_max(size, Ordering::Relaxed);
        TOTAL.fetch_add(size, Ordering::Relaxed);
    }
}
unsafe impl GlobalAlloc for Tracked {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { unsafe { System.dealloc(ptr, layout) } }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        observe(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Tracked = Tracked;
fn main() {
    for size in [1024, 262144] {
        for (name, setup, check, expected) in [
            ("scalar", format!("(define v (make-vector {size} #f))"),
                format!("(list (vector-length v) (vector-ref v {}))", size - 1), format!("({size} #f)")),
            ("shared-pair", format!("(define v (make-vector {size} (cons 1 2)))"),
                format!("(list (eq? (vector-ref v 0) (vector-ref v {})) (vector-ref v 0))", size - 1), "(#t (1 . 2))".into()),
            ("cycle", format!("(define v (make-vector {size} #f)) (vector-set! v {} v)", size - 1),
                format!("(list (vector-length v) (eq? v (vector-ref v {})))", size - 1), format!("({size} #t)")),
            ("shared-closure", format!("(define v (make-vector {size} (let ((x 42)) (lambda () x))))"),
                format!("(list ((vector-ref v 0)) ((vector-ref v {})))", size - 1), "(42 42)".into()),
        ] {
            let mut vm = Vm::default();
            vm.eval(&format!("(import (rnrs)) {setup} 0")).unwrap();
            vm.collect_garbage();
            MAXIMUM.store(0, Ordering::Relaxed);
            TOTAL.store(0, Ordering::Relaxed);
            ACTIVE.store(true, Ordering::Relaxed);
            vm.collect_garbage();
            ACTIVE.store(false, Ordering::Relaxed);
            let maximum = MAXIMUM.load(Ordering::Relaxed);
            let total = TOTAL.load(Ordering::Relaxed);
            assert_eq!(vm.eval(&check).unwrap().values, [expected], "{name}");
            println!("{name}\t{size}\t{maximum}\t{total}");
        }
    }
}
'''


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/gc-workspace-review' / target.stem
    (output / 'src').mkdir(parents=True, exist_ok=False)
    (output / 'src/main.rs').write_text(PROBE)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-gc-workspace-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    before = source_digests()
    expected = configure_consumer(ROOT, output)
    resolved = {}
    steps = []
    manifest = str(output / 'Cargo.toml')
    for command in [
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'metadata', '--offline', '--locked', '--format-version', '1'],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
        [str(ROOT / '.env/target/release/scheme-gc-workspace-review')],
    ]:
        try:
            run = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=600)
            step = {'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error)}
        steps.append(step)
        if step['exit_code']:
            break
        if command[:2] == ['cargo', 'metadata']:
            resolved = resolved_manifests(json.loads(run.stdout), expected)
    samples = []
    if len(steps) == 4 and steps[-1]['exit_code'] == 0:
        for line in steps[-1]['stdout'].splitlines():
            name, size, maximum, total = line.split('\t')
            samples.append({'name': name, 'size': int(size), 'max_allocation_bytes': int(maximum),
                            'total_requested_bytes': int(total), 'passed': int(maximum) < 65536 and int(total) < 131072})
    unchanged = before == source_digests()
    success = len(samples) == 8 and all(row['passed'] for row in samples) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(samples),
              'passed': sum(row['passed'] for row in samples), 'samples': samples, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged, 'execution': context(),
              'probe_sha256': hashlib.sha256(PROBE.encode()).hexdigest(),
              'scope': '公开VM对1024及262144槽的标量、共享pair、自环及共享闭包向量显式GC，用真实System代理分配器测量GC调用窗口；单次请求小于64KiB、总请求小于128KiB，随后验证成员、共享身份、环及闭包代码保活。不是任意对象图、全域OOM或暂停时延的证明。'}
    report['resolved_manifests'] = resolved
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'samples']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
