#!/usr/bin/env python3
"""远端验证多类资源失败后同一VM仍能执行安全表达式并保持状态一致。"""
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
use parrot_scheme_rust::{ErrorKind, Limits, ResourceLimits, Vm};

fn vm(resources: ResourceLimits, output_bytes: usize) -> Vm {
    Vm::new(Limits { resources, output_bytes, ..Default::default() }).unwrap()
}
fn healthy(machine: &mut Vm) {
    assert_eq!(machine.eval("(+ 40 2)").unwrap().values, ["42"]);
    assert_eq!(machine.eval("(list 1 2 3)").unwrap().values, ["(1 2 3)"]);
}
fn check(name: &str, mut machine: Vm, failing: &str, expected: ErrorKind) {
    healthy(&mut machine);
    let failure = machine.eval(failing).unwrap_err();
    assert_eq!(failure.kind, expected, "{name}: {failure:?}");
    let diagnostic = match name {
        "source" => "Source budget exhausted",
        "work" => "Work budget exhausted",
        "allocation" => "Allocation budget exhausted",
        "snapshot" => "Continuation snapshot budget exhausted",
        "output" => "Output limit exceeded",
        _ => unreachable!(),
    };
    assert_eq!(failure.message, diagnostic, "{name}");
    healthy(&mut machine);
    println!("{name}\t{:?}\t{}\ttrue", failure.kind, failure.message);
}
fn main() {
    check("source", vm(ResourceLimits { allocation_bytes: 32 << 20, source_bytes: 128, snapshot_bytes: 1 << 20, ..Default::default() }, 1 << 20), &format!(";{}\n42", "x".repeat(1024)), ErrorKind::Resource);
    check("work", vm(ResourceLimits { allocation_bytes: 32 << 20, source_bytes: 1 << 20, snapshot_bytes: 1 << 20, work_units: 1024, ..Default::default() }, 1 << 20), &format!(";{}\n42", "x".repeat(8192)), ErrorKind::Resource);
    check("allocation", vm(ResourceLimits { allocation_bytes: 4 << 20, source_bytes: 1 << 20, snapshot_bytes: 1 << 20, ..Default::default() }, 1 << 20), "(vector-length (make-vector 1000000 #f))", ErrorKind::Resource);
    check("snapshot", vm(ResourceLimits { allocation_bytes: 32 << 20, source_bytes: 1 << 20, snapshot_bytes: 4096, ..Default::default() }, 1 << 20), "(import (rnrs)) (let loop ((i 0) (kept '())) (if (= i 10000) i (loop (+ i 1) (cons (call/cc (lambda (k) k)) kept))))", ErrorKind::Resource);
    check("output", vm(ResourceLimits { allocation_bytes: 32 << 20, source_bytes: 1 << 20, snapshot_bytes: 1 << 20, ..Default::default() }, 32), "(display (make-string 1024 #\\a))", ErrorKind::Resource);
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
    output = ROOT / '.env/failure-recovery-review' / target.stem
    (output / 'src').mkdir(parents=True, exist_ok=False)
    (output / 'src/main.rs').write_text(PROBE)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-failure-recovery-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    before = source_digests()
    expected = configure_consumer(ROOT, output)
    resolved = {}
    manifest = str(output / 'Cargo.toml')
    steps = []
    for command in [
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'metadata', '--offline', '--locked', '--format-version', '1'],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
        [str(ROOT / '.env/target/release/scheme-failure-recovery-review')],
    ]:
        run = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=600)
        steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
        if command[:2] == ['cargo', 'metadata']:
            resolved = resolved_manifests(json.loads(run.stdout), expected)
    cases = []
    if len(steps) == 4 and steps[-1]['exit_code'] == 0:
        for line in steps[-1]['stdout'].splitlines():
            name, kind, diagnostic, passed = line.split('\t')
            cases.append({'name': name, 'error_kind': kind, 'diagnostic': diagnostic, 'passed': passed == 'true'})
    unchanged = before == source_digests()
    success = (all(s['exit_code'] == 0 for s in steps) and len(cases) == 5
               and all(case['passed'] for case in cases) and unchanged)
    report = {'schema_version': 1, 'success': success, 'tests': len(cases), 'passed': sum(c['passed'] for c in cases),
              'cases': cases, 'steps': steps, 'source_digests': before, 'source_unchanged': unchanged,
              'execution': context(), 'probe_sha256': hashlib.sha256(PROBE.encode()).hexdigest(),
              'scope': '同一公开VM分别注入source/work/allocation/snapshot/output五类资源失败；每次失败后继续(+ 40 2)及列表分配并核对42和(1 2 3)。通过仅证明这些受控上限下的恢复与错误分类，不证明任意宿主分配失败、断电恢复、设备OOM或所有对象图路径。'}
    report['resolved_manifests'] = resolved
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'cases']}, ensure_ascii=False))
    return 0 if success else 1

if __name__ == '__main__':
    raise SystemExit(main())
