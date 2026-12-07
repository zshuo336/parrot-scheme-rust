#!/usr/bin/env python3
"""远端以Python C99复数库独立核对主分支数值及有符号零，不替代逐位兼容验收。"""
import argparse
import cmath
import hashlib
import json
import math
from pathlib import Path
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def number(value):
    if math.isnan(value):
        return '+nan.0'
    if math.isinf(value):
        return '-inf.0' if value < 0 else '+inf.0'
    return repr(value)


def assertion(value, expression):
    if math.isnan(value):
        return f'(nan? {expression})'
    if math.isinf(value) or value == 0.0:
        return f'(eqv? {expression} {number(value)})'
    # 这是新专项的独立数值健康界限，不修改任何已有差分或ULP合同。
    return (f'(and (finite? {expression}) '
            f'(< (abs (- (/ {expression} {number(value)}) 1.0)) 4e-14))')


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
    work = ROOT / '.env/complex-grid-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'), work / 'jvm')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk', work / 'build')
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode, 'stdout': build.stdout, 'stderr': build.stderr}]
    axis = [-1e308, -2.0, -1.0, -0.5, -1e-300, -0.0,
            0.0, 1e-300, 0.5, 1.0, 2.0, 1e308]
    cases, oracle_errors = [], []
    for operation in ['asin', 'acos', 'atan', 'log']:
        for real in axis:
            for imaginary in axis:
                identity = f'{operation}/{real!r}/{imaginary!r}'
                try:
                    expected = getattr(cmath, operation)(complex(real, imaginary))
                except (ValueError, OverflowError) as error:
                    oracle_errors.append({'id': identity, 'reason': str(error)})
                    continue
                source = (f'(import (rnrs)) (let ((z ({operation} '
                          f'(make-rectangular {number(real)} {number(imaginary)})))) '
                          f'(and {assertion(expected.real, "(real-part z)")} '
                          f'{assertion(expected.imag, "(imag-part z)")}))')
                cases.append({'id': identity, 'program': source,
                              'oracle': {'real': number(expected.real), 'imaginary': number(expected.imag)}})
    if build.returncode == 0:
        for index, row in enumerate(cases):
            program = work / f'{index}.ss'
            program.write_text(row['program'] + '\n')
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                command = [*executable, str(program)]
                run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=30)
                steps.append({'command': command, 'exit_code': run.returncode,
                              'stdout': run.stdout, 'stderr': run.stderr})
                try:
                    row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
                except ValueError:
                    row[implementation] = None
            desired = {'output': '', 'values': ['#t'], 'error': None, 'exit_status': None}
            row['passed'] = all(row.get(k) == desired for k in ['java', 'rust'])
    unchanged = before == source_digests()
    complete = build.returncode == 0 and len(cases) + len(oracle_errors) == 4 * len(axis) ** 2
    report = {'schema_version': 1, 'success': complete and all(r.get('passed') for r in cases)
              and unchanged and frozen_unchanged(), 'tests': len(cases),
              'passed': sum(r.get('passed', False) for r in cases), 'cases': cases,
              'oracle_unavailable': oracle_errors, 'steps': steps, 'java_build': java_build,
              'java_reference_patch': reference, 'source_digests': before,
              'source_unchanged': unchanged, 'execution': context(),
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '四个复数主分支过程乘12x12固定有限坐标网格，以Python/cmath的独立C99计算为近似oracle，非零有限分量相对误差4e-14，零与无穷逐符号、NaN按类别。C99 oracle域错误明确记录不作成功计数。本专项仅用于数值和支路健康，不修改现有差分或ULP合同，不构成全复平面逐位兼容与正确舍入证明。'}
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'passed', 'oracle_unavailable']}))
    for row in cases:
        if not row.get('passed'):
            print(json.dumps(row, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
