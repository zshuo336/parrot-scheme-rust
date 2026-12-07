#!/usr/bin/env python3
"""逐对象分类数值谓词，避免将精确分数先舍入为binary64再判整数。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = (Path.home() / 'parrot/lang/scheme')
sys.path.insert(0, str(ROOT / 'tools'))
from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests


def cases():
    rows = []
    for identity, value, integer, complex_expected in [
        ('tiny-positive-rational', '(/ 1 (expt 10 400))', False, '(#t #t #t)'),
        ('tiny-negative-rational', '(/ -1 (expt 10 400))', False, '(#t #t #t)'),
        ('near-one-above-rational', '(/ (+ (expt 10 100) 1) (expt 10 100))', False, '(#t #t #t)'),
        ('near-one-below-rational', '(/ (- (expt 10 100) 1) (expt 10 100))', False, '(#t #t #t)'),
        ('huge-noninteger-rational', '(/ (+ (expt 10 400) 1) 2)', False, '(#t #f #f)'),
        ('exact-integer', '(expt 10 400)', True, '(#t #f #f)'),
        ('ordinary-rational', '3/2', False, '(#t #t #f)'),
        ('ordinary-inexact-integer', '3.0', True, '(#t #t #t)'),
        ('inexact-negative-zero', '-0.0', True, '(#t #t #t)'),
        ('inexact-fraction', '0.5', False, '(#t #t #f)'),
    ]:
        for complex_value in [False, True]:
            expression = f'(make-rectangular {value} 0.0)' if complex_value else value
            # 非精确零虚部触发两分量非精确化，必须按转换后的值分类。
            expected_integer = '#t' if integer else '#f'
            expected = complex_expected if complex_value else f'(#t #t {expected_integer})'
            rows.append((identity + ('-complex-zero' if complex_value else ''),
                         f'(let ((x {expression})) (list (real-valued? x) (rational-valued? x) (integer-valued? x)))', expected))
    for identity, expression, expected in [
        ('nonreal-complex', '1+2i', '(#f #f #f)'),
        ('positive-infinity', '+inf.0', '(#t #f #f)'),
        ('negative-infinity', '-inf.0', '(#t #f #f)'),
        ('nan', '+nan.0', '(#t #f #f)'),
        ('non-number', '#f', '(#f #f #f)'),
    ]:
        rows.append((identity,
                     f'(let ((x {expression})) (list (real-valued? x) (rational-valued? x) (integer-valued? x)))', expected))
    return rows


def main():
    if Path.cwd() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/numeric-predicate-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', ROOT / '.runtime/compat' / reference['patch_sha256'])
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [dict(command=command, exit_code=build.returncode, stdout=build.stdout, stderr=build.stderr)]
    if build.returncode:
        raise SystemExit(build.stderr)
    binary = ROOT / '.env/target/debug/scheme-probe'
    binary_sha = hashlib.sha256(binary.read_bytes()).hexdigest()
    results = []
    for identity, body, value in cases():
        source = '(import (rnrs)) ' + body
        expected = dict(output='', values=[value], error=None, exit_status=None)
        row = dict(id=identity, program=source, expected=expected)
        for language, prefix in [
            ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
            ('rust', [str(binary)]),
        ]:
            command = [*prefix, '/dev/stdin']
            run = subprocess.run(command, input=source, cwd=ROOT, capture_output=True, text=True, timeout=30)
            steps.append(dict(command=command, exit_code=run.returncode, stdout=run.stdout, stderr=run.stderr))
            row[language] = parse_probe(run.stdout) if run.returncode == 0 else None
        row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
        results.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = dict(schema_version=1, tests=len(results), passed=sum(row['passed'] for row in results),
                  success=all(row['passed'] for row in results) and unchanged and frozen,
                  cases=results, steps=steps, source_digests=before, source_unchanged=unchanged,
                  frozen_source_unchanged=frozen, java_reference_patch=reference,
                  java_build=java_build, binary_sha256=binary_sha, execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  scope='25组real/rational/integer-valued分类，极小、近整数和巨大精确分数与零虚部复数、浮点边界及非数总谓词；不代替完整数值塔验收。')
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps(dict(success=report['success'], tests=len(results), passed=report['passed'],
                         failures=[row for row in results if not row['passed']]), ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
