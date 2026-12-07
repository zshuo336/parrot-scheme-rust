#!/usr/bin/env python3
"""核对栈报告不能把缺失、损坏、重复或越界观察误记为成功。"""
import argparse
import json
from pathlib import Path

from evidence_context import context
from run_arm_emulation import allocator_resolution
from run_mcu_emulation import (
    matches_reference_sources, parse_fail_stop_evidence, parse_stack_evidence, parse_work_evidence,
)

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许指定远端')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    path = (ROOT / args.report).resolve()
    path.relative_to(ROOT / 'docs/evidence')
    if path.exists():
        parser.error('拒绝覆盖报告')
    row = 'STACK\t1048576\t65536\t983040\t256\n'
    valid = 'STACK-CHECK\tPASS\n' + row
    candidates = [
        ('valid', valid, True),
        ('missing', '', False),
        ('missing-self-check', row, False),
        ('failed-self-check', 'STACK-CHECK\tFAIL\n' + row, False),
        ('duplicate-self-check', 'STACK-CHECK\tPASS\n' + valid, False),
        ('duplicate-stack', valid + row, False),
        ('noninteger', valid.replace('65536', 'NaN'), False),
        ('zero-use', valid.replace('65536\t983040', '0\t1048576'), False),
        ('guard-damaged', valid.replace('65536\t983040', '1048324\t252'), False),
        ('wrong-total', valid.replace('1048576', '1048572'), False),
        ('wrong-guard', valid.replace('256', '128'), False),
        ('bad-sum', valid.replace('65536', '65540'), False),
        ('unaligned', valid.replace('65536\t983040', '65537\t983039'), False),
        ('negative', valid.replace('65536\t983040', '-4\t1048580'), False),
        ('extra-field', valid.replace('\t256\n', '\t256\tPASS\n'), False),
    ]
    cases = [{'name': name, 'passed': (parse_stack_evidence(output) is not None) == expected}
             for name, output, expected in candidates]
    fault = ('STACK-CHECK\tPASS\nOOM-PROBE\tARMED\nOOM-INJECTED\t1024\t1\n'
             'PANIC\tmemory allocation of 1024 bytes failed\n')
    for name, output, code, expected in [
        ('fault-valid', fault, 1, True),
        ('fault-runtime-zero-diagnostic', fault.replace('PANIC\tmemory allocation of 1024 bytes failed',
         'PANIC\tpanicked at library/alloc/src/alloc.rs:439:13:\nmemory allocation of 0 bytes failed'), 1, True),
        ('fault-wrong-diagnostic-size', fault.replace('memory allocation of 1024', 'memory allocation of 2048'), 1, False),
        ('fault-zero-exit', fault, 0, False),
        ('fault-signal', fault, -9, False),
        ('fault-missing-injection', fault.replace('OOM-INJECTED\t1024\t1\n', ''), 1, False),
        ('fault-wrong-size', fault.replace('1024', '2048'), 1, False),
        ('fault-wrong-order', fault.splitlines()[-1] + '\n' + '\n'.join(fault.splitlines()[:-1]), 1, False),
        ('fault-duplicate', fault + 'OOM-PROBE\tARMED\n', 1, False),
        ('fault-continued', fault + 'CASE\tlater\tPASS\n', 1, False),
        ('fault-complete', fault + 'COMPLETE\t18\tPASS\n', 1, False),
        ('fault-wrong-panic', fault.replace('memory allocation of 1024 bytes failed', 'unexpected return'), 1, False),
    ]:
        cases.append({'name': name, 'passed': (parse_fail_stop_evidence(output, code) is not None) == expected})
    work = 'SLICED-WORK\t2000\t246\t2000\t37'
    for name, record, expected in [
        ('work-valid', work, True),
        ('work-missing', '', False),
        ('work-duplicate', work + '\n' + work, False),
        ('work-wrong-limit', 'SLICED-WORK\t3000\t246\t3000\t37', False),
        ('work-stopped-early', 'SLICED-WORK\t2000\t246\t1999\t37', False),
        ('work-overshoot', 'SLICED-WORK\t2000\t246\t2001\t37', False),
        ('work-too-few-yields', work.replace('246', '1'), False),
        ('work-too-many-yields', work.replace('246', '2001'), False),
        ('work-empty-recovery', work.replace('37', '0'), False),
        ('work-no-reset', work.replace('37', '2000'), False),
        ('work-extra-field', work + '\tPASS', False),
        ('work-oversized-integer', work.replace('246', '1' * 5000), False),
    ]:
        cases.append({'name': name, 'passed': (parse_work_evidence(record) is not None) == expected})
    crates = {'crates/scheme/src/lib.rs': 'same'}
    current = dict(crates, **{'Cargo.lock': 'current'})
    for name, reference, expected in [
        ('reference-legacy', {'rust_sources': crates}, True),
        ('reference-current', {'source_digests': current}, True),
        ('reference-both', {'rust_sources': crates, 'source_digests': current}, True),
        ('reference-missing', {}, False),
        ('reference-stale-legacy', {'rust_sources': {}}, False),
        ('reference-stale-lock', {'source_digests': dict(current, **{'Cargo.lock': 'old'})}, False),
        ('reference-conflict-legacy', {'rust_sources': {}, 'source_digests': current}, False),
        ('reference-conflict-current', {'rust_sources': crates, 'source_digests': crates}, False),
    ]:
        cases.append({'name': name, 'passed': matches_reference_sources(reference, current) == expected})
    patched = {**current, 'third_party/num-bigint-0.4.8/src/lib.rs': 'numeric'}
    for name, record, expected in [
        ('patched-full', {'source_digests': patched}, True),
        ('patched-legacy-only', {'rust_sources': crates}, False),
        ('patched-stale-numeric', {'source_digests': current}, False),
        ('patched-both-disagree', {'source_digests': patched, 'rust_sources': {}}, False),
    ]:
        cases.append({'name': name, 'passed': matches_reference_sources(record, patched) == expected})
    def package(name, path, source=None):
        return dict(name=name, manifest_path=str(ROOT / path / 'Cargo.toml'), source=source)
    core = package('parrot-scheme-rust', 'crates/scheme')
    local = package('num-bigint', 'third_party/num-bigint-0.4.8')
    registry = package('num-bigint', '.env/cargo/registry', 'registry+index')
    for name, packages, expected in [
        ('arm-local-resolution', [core, local], True),
        ('arm-registry-resolution', [core, registry], False),
        ('arm-duplicate-resolution', [core, local, registry], False),
        ('arm-missing-runtime', [local], False),
    ]:
        actual = allocator_resolution({'packages': packages}, ROOT)
        cases.append({'name': name, 'passed': bool(actual) == expected})
    data = {'schema_version': 1, 'success': all(case['passed'] for case in cases),
            'tests': len(cases), 'passed': sum(case['passed'] for case in cases),
            'cases': cases, 'execution': context(),
            'scope': '栈、终止、分片预算、参考来源摘要及 ARM64 数值依赖解析正反例。'}
    with path.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps(data, ensure_ascii=False))
    return 0 if data['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
