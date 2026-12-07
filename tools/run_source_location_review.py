#!/usr/bin/env python3
"""在远端比较冻结JVM及Rust对重复表达式的精确失败来源。"""
import argparse
import hashlib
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
        raise SystemExit('拒绝覆盖旧报告')
    before = source_digests()
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    output = ROOT / '.env/source-location-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    steps = []

    def run(command):
        try:
            result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                    'stderr': text(failure.stderr), 'timed_out': True}
        steps.append(step)
        return step

    cases = [
        ('repeated-top', '(import (rnrs))\n(define x (list 1))\n(car x)\n(set! x 1)\n(car x)\n', 5, 1),
        ('repeated-nested', '(import (rnrs))\n(let ((x (list 1)))\n (car x)\n (set! x 1)\n (car x))\n', 5, 2),
        ('duplicate-branch', '(import (rnrs))\n(define x 1)\n(if #f\n    (car x)\n    (car x))\n', 5, 5),
        ('repeated-closure', '(import (rnrs))\n(define x (list 1))\n(define (f) (car x))\n(f)\n(set! x 1)\n(f)\n', 3, 13),
        ('unicode-column', '(import (rnrs))\n(define x 1)\n(begin "\U0001f600\u4e2d" (car x))\n', 3, 13),
    ]
    for index, ending in enumerate(['\n', '\r', '\r\n', '\x85', '\r\x85', '\u2028']):
        code = ending.join(['(import (rnrs))', '(define x (list 1))', '(car x)',
                            '(set! x 1)', '(car x)', ''])
        cases.append((f'physical-ending-{index}', code, 5, 1))
    results = []
    build = run(['cargo', 'build', '--offline', '--locked', '--release', '--workspace'])
    if build['exit_code'] == 0:
        implementations = [
            ('java', ['java', '-jar', str(jar)]),
            ('rust', [str(ROOT / '.env/target/release/parrot-scheme-rust')]),
        ]
        for name, code, line, column in cases:
            path = output / (name + '.ss')
            path.write_bytes(code.encode('utf-8'))
            sha = hashlib.sha256(code.encode('utf-8')).hexdigest()
            expected = f'源码 {path}:{line}:{column}@sha256:{sha}'
            actual = {}
            for implementation, command in implementations:
                step = run([*command, str(path)])
                actual[implementation] = step
            passed = all(step['exit_code'] == 1 and step['stdout'] == ''
                         and '[type]' in step['stderr']
                         and expected in step['stderr'].splitlines() for step in actual.values())
            results.append({'id': name, 'source': code, 'source_sha256': sha,
                            'expected_source_line': expected, 'passed': passed, 'actual': actual})
            print(f'{name}: {passed}', flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    report = {'schema_version': 1, 'success': len(results) == len(cases)
              and all(case['passed'] for case in results) and unchanged,
              'tests': len(results), 'planned_tests': len(cases), 'cases': results, 'steps': steps,
              'source_unchanged': unchanged, 'source_digests': before,
              'jvm_reference': reference, 'execution': context(),
              'probe_sha256': digest(Path(__file__)),
              'binary_sha256': digest(ROOT / '.env/target/release/parrot-scheme-rust'),
              'scope': '重复顶层/嵌套表达式、分支、闭包、补充平面标量列及六类物理换行共11项，比较真实CLI失败类别、退出码、源码行列及SHA256。保留双方完整stderr，不比较不同VM的指令名、合成过程名和首行诊断排版，不代替全部生成语法来源审计。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': report['success'], 'tests': len(results)}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
