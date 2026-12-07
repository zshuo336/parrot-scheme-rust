#!/usr/bin/env python3
"""仅在指定远端核对核心初始化及算术保留值的冻结行为。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def cases():
    rows = []
    for operation in ['+', '*', 'abs']:
        for number in ['42', '42.0', '-0.0']:
            rows.append((f'identity-{operation}-{number}',
                         f'(import (rnrs)) (let ((x {number})) (eq? x ({operation} x)))',
                         ['#t'], None))
    rows.append(('abs-negative-zero', '(import (rnrs)) (eqv? (abs -0.0) -0.0)',
                 ['#t'], None))
    rows.append(('program-definition-reentry',
                 '(import (rnrs)) (define resume #f) (define passes 0) '
                 '(define answer (call/cc (lambda (k) (set! resume k) 1))) '
                 '(set! passes (+ passes 1)) (if (= passes 1) (resume 2) answer)',
                 [], 'assertion'))
    rows.append(('local-definition-reentry',
                 '(import (rnrs)) (let ((resume #f) (passes 0)) '
                 '(letrec* ((answer (call/cc (lambda (k) (set! resume k) 1)))) '
                 '(set! passes (+ passes 1)) (if (= passes 1) (resume 2) answer)))',
                 [], 'assertion'))
    rows.append(('library-definition-reentry',
                 '(library (unit) (export slot answer) (import (rnrs)) '
                 '(define slot (vector #f #t)) '
                 '(define answer (call/cc (lambda (k) (vector-set! slot 0 k) 1)))) '
                 '(import (rnrs) (unit)) '
                 '(if (vector-ref slot 1) '
                 '(begin (vector-set! slot 1 #f) ((vector-ref slot 0) 2)) answer)',
                 [], 'assertion'))
    rows.append(('program-mutable-definition',
                 '(import (rnrs)) (define answer 1) (set! answer 42) answer',
                 ['42'], None))
    return rows


def complex_cases():
    rows = []
    for operation in ['asin', 'acos', 'atan']:
        for sign in ['+', '-']:
            for size in ['1e308', '1e-300']:
                if operation == 'atan' or size == '1e308':
                    positive = (sign == '+') != (operation == 'acos')
                    comparison = '>' if positive else '<'
                    source = (f'(import (rnrs)) (let ((z ({operation} 0.0{sign}{size}i))) '
                              '(list (finite? (real-part z)) (finite? (imag-part z)) '
                              f'({comparison} (imag-part z) 0)))')
                    rows.append((f'{operation}-imaginary-{sign}-{size}', source,
                                 ['(#t #t #t)'], None))
    for operation, number in [
        ('log', '1.7e308+1.7e308i'),
        ('log', '1.7e308-1.7e308i'),
        ('sqrt', '1.7e308+1.7e308i'),
        ('sqrt', '-1.7e308+1.7e308i'),
        ('exp', '710.0+0.7853981633974483i'),
    ]:
        source = (f'(import (rnrs)) (let ((z ({operation} {number}))) '
                  '(list (finite? (real-part z)) (finite? (imag-part z)) '
                  '(> (real-part z) 0) (> (imag-part z) 0)))')
        expected = '(#t #t #t #f)' if number.endswith('-1.7e308i') else '(#t #t #t #t)'
        rows.append((f'{operation}-{number}', source, [expected], None))
    rows.append(('division-scaled-finite-result',
                 '(import (rnrs)) (let ((z (/ 1.0+1.0i 1.0e-308+1.0e-308i))) '
                 '(list (finite? (real-part z)) (> (real-part z) 0) (zero? (imag-part z))))',
                 ['(#t #t #t)'], None))
    return rows


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--complex', action='store_true')
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/core-boundary-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'),
                        work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk',
                                 work / 'java-build')
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    planned, records = complex_cases() if args.complex else cases(), []
    if build.returncode == 0:
        for index, (identity, source, values, error) in enumerate(planned):
            program = work / f'{index}.ss'
            program.write_text(source + '\n')
            expected = {'output': '', 'values': values, 'error': error, 'exit_status': None}
            row = {'id': identity, 'program': source, 'expected': expected}
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                argv = [*executable, str(program)]
                run = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True, timeout=30)
                steps.append({'command': argv, 'exit_code': run.returncode,
                              'stdout': run.stdout, 'stderr': run.stderr})
                try:
                    row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
                except ValueError:
                    row[implementation] = None
            row['passed'] = all(row[k] == expected for k in ['java', 'rust'])
            records.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = {'schema_version': 1, 'execution': context(),
              'success': len(records) == len(planned) and all(r['passed'] for r in records)
              and unchanged and frozen, 'tests': len(planned), 'executed': len(records),
              'passed': sum(r['passed'] for r in records), 'cases': records, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'java_build': java_build,
              'java_reference_patch': reference,
              'suite': 'complex' if args.complex else 'core',
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': ('复数反三角、log/sqrt/exp及除法的极大/极小分量；以有限性、符号及非零的解析预期核对两实现，不用相互一致代替数学正确，也不裁定全部复数分支和逐位舍入。'
                        if args.complex else
                        '单参数+/ *及非负abs的保留对象、abs负零、程序/局部/库定义的续延重入拒绝和合法赋值；以冻结行为为兼容政策，不将数值eq身份提升为R6RS普遍保证。')}
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'executed', 'passed']}))
    for row in records:
        if not row['passed']:
            print(json.dumps(row, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
