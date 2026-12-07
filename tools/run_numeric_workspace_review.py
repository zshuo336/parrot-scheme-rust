#!/usr/bin/env python3
"""远端比较大位宽舍入的工作预算拒绝与小位宽/非精确对照。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from run_reader_lexical_review import scheme_string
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
    output = ROOT / '.env/numeric-workspace-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    steps = []

    def run(command):
        try:
            result = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error),
                    'stdout': '', 'stderr': ''}
        steps.append(step)
        return step

    build = run(['cargo', 'build', '--release', '--offline', '--locked', '--workspace',
                 '--manifest-path', str(ROOT / 'Cargo.toml')])
    planned = [
        ('wide-low', '#e1.5|65536', 150000, 'resource'),
        ('wide-high', '#e1.5|65536', 100000000, None),
        ('zero-wide-low', '#e0.0|65536', 150000, 'resource'),
        ('narrow-low', '#e1.5|2', 150000, None),
        ('inexact-wide-low', '1.5|65536', 150000, None),
        ('zero-width-low', '#e1.5|0', 150000, None),
    ]
    results = []
    if build['exit_code'] == 0:
        implementations = {'java': ['java', '-jar', str(jar)],
                           'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
        for name, token, budget, error in planned:
            source = '(import (rnrs)) (begin (string->number ' + scheme_string(token) + ') 42)'
            path = output / (name + '.ss')
            path.write_text(source)
            actual = {language: run([*command, '--work-budget', str(budget), str(path)])
                      for language, command in implementations.items()}
            passed = all(step['exit_code'] == (1 if error else 0)
                         and (f'[{error}]' in step['stderr'] if error else
                              not step['stderr'] and step['stdout'] == '42\n')
                         for step in actual.values())
            results.append({'id': name, 'source': source, 'work_budget': budget,
                            'expected_error': error, 'actual': actual, 'passed': passed})
            print(f'{name}: {passed}', flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = len(results) == len(planned) and all(case['passed'] for case in results) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(results),
              'planned_tests': len(planned), 'passed': sum(case['passed'] for case in results),
              'cases': results, 'steps': steps, 'source_digests': before,
              'source_unchanged': unchanged, 'execution': context(),
              'jvm_reference': reference,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '65536位精确舍入的低/高工作预算、零值及窄位宽/非精确/零位宽控制六组双CLI对照；不证明全域OOM恢复或设备最大时延。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': len(results), 'passed': report['passed']}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
