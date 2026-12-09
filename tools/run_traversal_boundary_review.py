#!/usr/bin/env python3
"""远端核对遍历过程的参数检查顺序和可观察条件载荷。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from compat import parse_probe
from evidence_context import context
from jvm_cli_artifacts import build_current_probe, current_cli_identity
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def cases():
    result = []
    for name in ['map', 'for-each']:
        for suffix, call, expected in [
            ('missing-input', f'({name} values)', '(#f "Expected at least one list" ())'),
            ('invalid-empty', f"({name} #f '())", f'({name} "Expected procedure" (#f))'),
            ('invalid-nonempty', f"({name} #f '(1))", f'({name} "Expected procedure" (#f))'),
            ('length-before-procedure', f"({name} #f '(1) '())", '(#f "Lists must have equal lengths" ())'),
            ('length', f"({name} values '(1) '())", '(#f "Lists must have equal lengths" ())'),
        ]:
            result.append((name + '/' + suffix, call, expected))
    result.extend([
        ('vector-map/missing-input', '(vector-map values)', '(#f "Expected at least one list" ())'),
        ('vector-map/invalid-procedure', "(vector-map #f '#(1))", '(map "Expected procedure" (#f))'),
        ('vector-map/length-before-procedure', "(vector-map #f '#(1) '#())",
         '(#f "Lists must have equal lengths" ())'),
    ])
    for name, first, rest in [('vector-for-each', "'#(1)", "'#()"), ('string-for-each', '"a"', '""')]:
        invalid = f'({name} "Expected procedure" (#f))'
        result.extend([
            (name + '/missing-input', f'({name} values)',
             '(#f "differential.ss:1:187 [arity] Procedure argument count mismatch" ())'),
            (name + '/invalid-procedure', f'({name} #f {first})', invalid),
            (name + '/procedure-before-length', f'({name} #f {first} {rest})', invalid),
            (name + '/length', f'({name} values {first} {rest})', f'({name} "Inputs must have equal lengths" ())'),
        ])
    for name in ['find', 'filter', 'partition', 'remp', 'memp', 'assp', 'for-all', 'exists']:
        for label, value in [('empty', "'()"), ('nonempty', "'((1))")]:
            result.append((name + '/invalid-' + label, f'({name} #f {value})',
                           f'({name} "Expected procedure" (#f))'))
    for name in ['for-all', 'exists']:
        result.extend([
            (name + '/missing-list', f'({name} values)',
             f'({name} "Expected at least one list" ())'),
            (name + '/prefix-length', f"({name} values '() '(1))",
             '(#f "Lists must have equal lengths" ())'),
            (name + '/prefix-pair', f"({name} values '(1) '())",
             '(#f "Expected pair in list traversal" ())'),
        ])
    for name in ['fold-left', 'fold-right']:
        result.extend([
            (name + '/missing-list', f'({name} values 0)',
             '(#f "Expected at least one list" ())'),
            (name + '/length-before-procedure', f"({name} #f 0 '(1) '())",
             '(#f "Lists must have equal lengths" ())'),
            (name + '/invalid-empty', f"({name} #f 0 '())",
             f'({name} "Expected procedure" (#f))'),
            (name + '/invalid-nonempty', f"({name} #f 0 '(1))",
             f'({name} "Expected procedure" (#f))'),
            (name + '/empty', f"({name} + 42 '())", '42'),
        ])
    for name in ['filter', 'partition', 'remp']:
        result.append((name + '/improper-list-before-callback',
                       '(let ((calls 0)) '
                       '(guard (c ((assertion-violation? c) (list \'assertion calls))) '
                       f"({name} (lambda (x) (set! calls (+ calls 1)) #t) '(1 2 . 3)) "
                       "(list 'accepted calls)))", '(assertion 0)'))
    return result


def run_review(planned, scope, workspace):
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env' / workspace / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = current_cli_identity(ROOT)
    cp, java_build = build_current_probe(ROOT, work, reference)
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [dict(command=command, exit_code=build.returncode,
                  stdout=build.stdout, stderr=build.stderr)]
    rows = []
    if build.returncode == 0:
        for identity, call, value in planned:
            source = ('(import (rnrs)) (guard (c ((assertion-violation? c) '
                      '(list (if (who-condition? c) (condition-who c) #f) '
                      '(condition-message c) (if (irritants-condition? c) '
                      "(condition-irritants c) '())))) " + call + ')')
            expected = dict(output='', values=[value], error=None, exit_status=None)
            row = dict(id=identity, program=source, expected=expected)
            for language, prefix in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                command = [*prefix, '/dev/stdin']
                run = subprocess.run(command, input=source, cwd=ROOT,
                                     capture_output=True, text=True, timeout=30)
                steps.append(dict(command=command, exit_code=run.returncode,
                                  stdout=run.stdout, stderr=run.stderr))
                row[language] = parse_probe(run.stdout) if run.returncode == 0 else None
            row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
            rows.append(row)
    unchanged, frozen = before == source_digests(), (reference == current_cli_identity(ROOT))
    report = dict(schema_version=1, tests=len(rows), passed=sum(r['passed'] for r in rows),
                  success=len(rows) == len(planned) and all(r['passed'] for r in rows)
                  and unchanged and frozen,
                  cases=rows, steps=steps, source_digests=before, source_unchanged=unchanged,
                  jvm_reference_unchanged=frozen, jvm_reference=reference,
                  java_build=java_build, execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  case_tool_sha256=hashlib.sha256(Path(sys.argv[0]).read_bytes()).hexdigest(),
                  cases_sha256=hashlib.sha256(json.dumps(planned, ensure_ascii=False).encode()).hexdigest(),
                  scope=scope)
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps(dict(success=report['success'], tests=len(rows), passed=report['passed'],
                         failures=[r for r in rows if not r['passed']]), ensure_ascii=False))
    return 0 if report['success'] else 1


def main():
    return run_review(
        cases(),
        '遍历与列表工具的输入缺失、检查顺序、who/message/irritants及非法列表回调副作用；具体载荷属于JVM兼容合同，不声称R6RS规定全部诊断文字。',
        'traversal-boundary-review')


if __name__ == '__main__':
    raise SystemExit(main())
