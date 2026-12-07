#!/usr/bin/env python3
"""远端以独立分配器探针检查重复符号的实际驻留分配，拒绝按元素深复制名称。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
PROBE = r'''
use parrot_scheme_rust::Vm;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tracked;
static LIVE: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Tracked {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let value = unsafe { System.alloc(layout) };
        if !value.is_null() { LIVE.fetch_add(layout.size(), Ordering::Relaxed); }
        value
    }
    unsafe fn dealloc(&self, value: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(value, layout) };
    }
    unsafe fn realloc(&self, value: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(value, old, size) };
        if !result.is_null() {
            if size >= old.size() { LIVE.fetch_add(size - old.size(), Ordering::Relaxed); }
            else { LIVE.fetch_sub(old.size() - size, Ordering::Relaxed); }
        }
        result
    }
}
#[global_allocator]
static ALLOCATOR: Tracked = Tracked;

fn main() {
    for name_length in [1, 4096] {
        for elements in [1024, 4096] {
            let mut vm = Vm::default();
            vm.eval(&format!("(define s (string->symbol (make-string {name_length} #\\s))) 42")).unwrap();
            vm.collect_garbage();
            let before = LIVE.load(Ordering::Relaxed);
            vm.eval(&format!("(define v (make-vector {elements} s)) 42")).unwrap();
            vm.collect_garbage();
            let after = LIVE.load(Ordering::Relaxed);
            let retained = after.saturating_sub(before);
            let check = vm.eval("(list (eq? (vector-ref v 0) s) (eq? (vector-ref v 0) (vector-ref v (- (vector-length v) 1))))").unwrap();
            assert_eq!(check.values, ["(#t #t)"]);
            println!("{name_length}\t{elements}\t{retained}");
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
    output = ROOT / '.env/symbol-memory-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    (output / 'src').mkdir()
    (output / 'src/main.rs').write_text(PROBE)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-symbol-memory-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    before = source_digests()
    manifest = str(output / 'Cargo.toml')
    steps = []
    commands = [['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
                ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
                [str(ROOT / '.env/target/release/scheme-symbol-memory-review')]]
    for command in commands:
        try:
            result = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=300)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timed_out': True,
                    'stdout': str(error.stdout or ''), 'stderr': str(error.stderr or '')}
        steps.append(step)
        if step['exit_code'] != 0:
            break
    samples = []
    if len(steps) == 3 and steps[-1]['exit_code'] == 0:
        for line in steps[-1]['stdout'].splitlines():
            length, elements, retained = map(int, line.split('\t'))
            samples.append({'symbol_scalars': length, 'elements': elements, 'retained_bytes': retained})
    comparisons = []
    for elements in [1024, 4096]:
        data = {sample['symbol_scalars']: sample['retained_bytes']
                for sample in samples if sample['elements'] == elements}
        if len(data) == 2:
            extra = data[4096] - data[1]
            comparisons.append({'elements': elements, 'long_minus_short_bytes': extra,
                                'maximum_extra_bytes': 65536, 'passed': extra <= 65536})
    unchanged = before == source_digests()
    success = (len(samples) == 4 and len(comparisons) == 2
               and all(row['passed'] for row in comparisons) and unchanged)
    report = {'schema_version': 1, 'success': success, 'tests': 2,
              'passed': sum(row['passed'] for row in comparisons), 'samples': samples,
              'comparisons': comparisons, 'steps': steps, 'source_digests': before,
              'source_unchanged': unchanged, 'execution': context(),
              'probe_sha256': hashlib.sha256(PROBE.encode()).hexdigest(),
              'scope': '公开Vm API及System代理分配器测量1024/4096元素容器驻留分配，比较1与4096标量名称，额外驻留不得超过64KiB；验证符号eq?及GC后有效性。只检查重复符号深复制风险，不证明全域OOM、分配峰值或设备RAM。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'samples', 'comparisons', 'source_unchanged']}))
    if any(step['exit_code'] != 0 for step in steps):
        print(steps[-1]['stdout'][-4000:] + steps[-1]['stderr'][-4000:])
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
