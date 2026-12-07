#!/usr/bin/env python3
"""远端对照四个标准浮点打印入口的有限工作预算与正常输出。"""
import argparse
import json
from pathlib import Path
import subprocess

from compat import digest
from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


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
    before = source_digests()
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    output = ROOT / '.env/decimal-budget-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    steps = []

    def run(command):
        try:
            result = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                    'stderr': text(failure.stderr), 'timed_out': True}
        steps.append(step)
        return step

    compile_rust = run(['cargo', 'build', '--offline', '--locked', '--release', '--workspace',
                        '--manifest-path', str(ROOT / 'Cargo.toml')])
    cases = []
    if compile_rust['exit_code'] == 0:
        implementations = {
            'java': ['java', '-jar', str(jar)],
            'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')],
        }
        entries = [('number-string', '(number->string {number})'),
                   ('write', '(write {number})'), ('display', '(display {number})'),
                   ('put-datum', '(put-datum (current-output-port) {number})')]
        for name, expression in entries:
            for label, number, budget, exhausted in [
                ('limited', '1.2345678901234567', 150000, True),
                ('normal', '1.2345678901234567', 10000000, False),
                ('zero-control', '0.0', 150000, False),
                ('nan-control', '+nan.0', 150000, False),
            ]:
                source = ('(import (rnrs)) (do ((i 0 (+ i 1))) ((= i 100) 42) '
                          + expression.format(number=number) + ')')
                path = output / f'{name}-{label}.ss'
                path.write_text(source)
                actual = {implementation: run([*command, '--work-budget', str(budget), str(path)])
                          for implementation, command in implementations.items()}
                passed = all(step['exit_code'] == (1 if exhausted else 0)
                             and ('[resource]' in step['stderr'] if exhausted else not step['stderr'])
                             for step in actual.values())
                if not exhausted:
                    passed = passed and actual['java']['stdout'] == actual['rust']['stdout']
                cases.append({'id': name + '-' + label, 'passed': passed, 'source': source,
                              'work_budget': budget, 'expected_resource_failure': exhausted, 'actual': actual})
                print(f'{name}-{label}: {passed}', flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = len(cases) == 16 and all(case['passed'] for case in cases) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(cases), 'planned_tests': 16,
              'passed': sum(case['passed'] for case in cases), 'cases': cases, 'steps': steps,
              'source_unchanged': unchanged, 'source_digests': before, 'execution': context(),
              'jvm_reference': reference, 'probe_sha256': digest(Path(__file__)),
              'scope': '四个标准打印入口的有限工作预算拒绝、充足预算逐字节输出及零/NaN对照共16组；有限预算的中间输出完整保留，不要求两种VM的其他内部计费逐单位相同，不证明全数值工作区、硬实时或所有取消时延。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': len(cases), 'passed': report['passed']}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
