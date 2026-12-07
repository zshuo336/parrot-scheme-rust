#!/usr/bin/env python3
"""在指定远端核对字节向量固有限制、可捕获条件及边界值。"""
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
    for kind in ['uint', 'sint']:
        bodies = [
            ('ref', f'(bytevector-{kind}-ref #vu8() 0 (endianness big) 8193)'),
            ('set', f'(bytevector-{kind}-set! (make-bytevector 1 7) 0 0 (endianness little) 8193)'),
            ('to-list', f'(bytevector->{kind}-list #vu8() (endianness big) 8193)'),
            ('from-list', f'({kind}-list->bytevector (quote ()) (endianness little) 8193)'),
        ]
        for suffix, body in bodies:
            source = ('(guard (c ((implementation-restriction-violation? c) (quote restriction)) '
                      '((assertion-violation? c) (quote assertion)) (else (quote other))) '
                      + body + ' (quote accepted))')
            rows.append((kind + '/' + suffix + '/field-limit', source, 'restriction'))
        body = (f'({kind}-list->bytevector (vector->list (make-vector 129 0)) '
                '(endianness big) 8192)')
        rows.append((kind + '/output-limit',
                     '(guard (c ((implementation-restriction-violation? c) (quote restriction)) '
                     '(else (quote other))) ' + body + ' (quote accepted))', 'restriction'))
        rows.append((kind + '/largest-field',
                     f'(bytevector-{kind}-ref (make-bytevector 8192 0) 0 (endianness big) 8192)', '0'))
        rows.append((kind + '/largest-output',
                     f'(bytevector-length ({kind}-list->bytevector '
                     '(vector->list (make-vector 128 0)) (endianness little) 8192))', '1048576'))
    return rows


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/bytevector-limit-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', work / 'java-build')
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [dict(command=command, exit_code=build.returncode, stdout=build.stdout, stderr=build.stderr)]
    records = []
    if build.returncode == 0:
        for identity, body, value in cases():
            source = '(import (rnrs)) ' + body
            expected = dict(output='', values=[value], error=None, exit_status=None)
            row = dict(id=identity, program=source, expected=expected)
            for language, prefix in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                command = [*prefix, '/dev/stdin']
                result = subprocess.run(command, input=source, cwd=ROOT,
                                        capture_output=True, text=True, timeout=60)
                steps.append(dict(command=command, exit_code=result.returncode,
                                  stdout=result.stdout, stderr=result.stderr))
                row[language] = parse_probe(result.stdout) if result.returncode == 0 else None
            row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
            records.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = dict(schema_version=1, tests=len(records), passed=sum(r['passed'] for r in records),
                  success=len(records) == len(cases()) and all(r['passed'] for r in records)
                  and unchanged and frozen, cases=records, steps=steps,
                  source_digests=before, source_unchanged=unchanged,
                  frozen_source_unchanged=frozen, java_reference_patch=reference,
                  java_build=java_build, execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  scope='有符号及无符号字节向量的8192字节字段、1048576字节结果上限与可捕获实现限制；限值属于冻结实现合同，不是R6RS统一容量要求。')
    with destination.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps(dict(success=report['success'], tests=len(records), passed=report['passed'],
                         failures=[r for r in records if not r['passed']]), ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
