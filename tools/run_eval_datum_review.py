#!/usr/bin/env python3
"""仅在指定远端核对动态eval的datum表示域及嵌套拒绝行为。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from jvm_cli_artifacts import current_cli_identity
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases():
    rows = [(name, expression, 'assertion\n') for name, expression in [
        ('unspecified', 'u'), ('eof', '(eof-object)'), ('procedure', 'car'),
        ('port', '(current-output-port)'), ('environment', 'env'),
        ('hashtable', '(make-eq-hashtable)'),
        ('quoted-unspecified', "(list 'quote u)"),
        ('argument-unspecified', "(list '+ 1 u)"),
        ('dotted-unspecified', "(cons 'quote u)"),
        ('vector-unspecified', '(vector u)'),
        ('nested-unspecified', "(list 'quote (vector (list u)))"),
        ('quoted-dotted-unspecified', "(list 'quote (cons 1 u))"),
        ('unvisited-unspecified', "(list 'if #t 42 u)"),
        ('preflight-before-effect', "(list 'begin '(display 99) u)"),
    ]]
    rows.extend([
        ('integer', '42', '42\n'),
        ('shared-acyclic', "(let ((x (list 1 2))) (list 'quote (vector x x)))",
         '#((1 2) (1 2))\n'),
        ('string', '"ok"', '"ok"\n'),
        ('bytevector', '#vu8(1 2)', '#vu8(1 2)\n'),
    ])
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
    directory = ROOT / '.env/eval-datum-review' / destination.stem
    directory.mkdir(parents=True, exist_ok=False)
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    before = source_digests()
    command = ['cargo', 'build', '--offline', '--locked', '--release',
               '-p', 'parrot-scheme-rust-cli']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    commands = {'java': ['java', '-jar', str(jar)],
                'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
    records = []
    if build.returncode == 0:
        for name, expression, expected in cases():
            source = ("(import (rnrs) (rnrs eval)) "
                      "(let ((u (if #f #f)) (env (environment '(rnrs)))) "
                      "(guard (e ((assertion-violation? e) 'assertion) (else 'other)) "
                      f'(eval {expression} env)))')
            path = directory / (name + '.ss')
            path.write_text(source)
            observed = {}
            for implementation, prefix in commands.items():
                try:
                    result = subprocess.run(prefix + [str(path)], capture_output=True,
                                            text=True, timeout=30)
                    observed[implementation] = {
                        'exit_code': result.returncode, 'stdout': result.stdout,
                        'stderr': result.stderr,
                        'passed': result.returncode == 0 and result.stdout == expected
                        and not result.stderr,
                    }
                except subprocess.TimeoutExpired:
                    observed[implementation] = {'exit_code': 124, 'passed': False}
            records.append({'name': name, 'source': source, 'expected_output': expected,
                            'observed': observed,
                            'passed': all(value['passed'] for value in observed.values())})
    unchanged, frozen = before == source_digests(), reference == current_cli_identity(ROOT)
    report = {'schema_version': 1, 'execution': context(), 'source_digests': before,
              'source_unchanged': unchanged, 'frozen_source_unchanged': frozen,
              **reference,
              'rust_binary_sha256': sha(Path(commands['rust'][0])) if build.returncode == 0 else None,
              'build': {'command': command, 'exit_code': build.returncode,
                        'stdout': build.stdout, 'stderr': build.stderr},
              'tests': len(cases()), 'executed': len(records),
              'passed': sum(row['passed'] for row in records), 'cases': records,
              'success': build.returncode == 0 and len(records) == len(cases())
              and all(row['passed'] for row in records) and unchanged and frozen,
              'tool_sha256': sha(Path(__file__)),
              'scope': '动态eval的18类datum表示域、嵌套及未执行分支拒绝、转换前无程序副作用、共享无环正例；真实双CLI独立预期，不替代完整eval及R6RS验收。'}
    with destination.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'executed', 'passed']}))
    for row in records:
        if not row['passed']:
            print(json.dumps(row, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
