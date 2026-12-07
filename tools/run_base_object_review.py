#!/usr/bin/env python3
"""远端比较基础对象的存储身份、列表下标及UTF16拼接限制。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def cases():
    result = [
        ('numeric-distinct-identities',
         '(list (eq? (+ 1 1) (+ 1 1)) (eqv? (+ 1 1) (+ 1 1)) '
         '(eq? (+ 1.0 1.0) (+ 1.0 1.0)))', '(#f #t #f)\n'),
        ('numeric-retained-identity', '(let ((x (+ 1 1))) (list (eq? x x) (eqv? x x)))', '(#t #t)\n'),
        ('compound-distinct-identities',
         '(list (eq? (list 1) (list 1)) (eq? (vector 1) (vector 1)) '
         '(eq? (string #\\a) (string #\\a)))', '(#f #f #f)\n'),
        ('symbol-character-value-identities',
         '(list (eq? (string->symbol "a") \'a) (eq? (integer->char 65) #\\A))', '(#t #t)\n'),
        ('equality-wide-vector-traversal',
         '(guard (c ((assertion-violation? c) \'assertion) (else \'wrong)) '
         '(equal? (list (make-vector 524288 #f) (make-vector 524288 #f)) '
         '(list (make-vector 524288 #f) (make-vector 524288 #f))))', '#t\n'),
    ]
    for name in ['list-tail', 'list-ref']:
        for count in [1048575, 1048576, 2147483648]:
            expression = f'({name} x {count})'
            expression = f'(eq? {expression} x)' if name == 'list-tail' else expression
            program = ('(guard (c ((assertion-violation? c) \'assertion) (else \'wrong)) '
                       '(let ((x (list 7))) (set-cdr! x x) ' + expression + '))')
            expected = ('#t' if name == 'list-tail' else '7') if count < 2147483648 else 'assertion'
            result.append((f'{name}-{count}', program, expected + '\n'))
    for label, character, count, suffix in [
        ('bmp', '#\\a', 1048575, ''),
        ('supplementary', '#\\x1F600', 524288, ''),
        ('supplementary-extra', '#\\x1F600', 524289, ''),
        ('mixed', '#\\x1F600', 524288, 'a'),
        ('scalar-limit', '#\\x1F600', 1048575, 'a'),
        ('scalar-over', '#\\x1F600', 1048575, 'ab'),
    ]:
        length = count + len(suffix)
        expected = str(length) if length <= 1048576 else 'restriction'
        program = ('(guard (c ((implementation-restriction-violation? c) \'restriction) '
                   f'(else \'wrong)) (string-length (string-append (make-string {count} {character}) "{suffix}")))')
        result.append((f'append-{label}', program, expected + '\n'))
    return result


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
    output = ROOT / '.env/base-object-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    steps = []

    def run(command):
        try:
            process = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': process.returncode,
                    'stdout': process.stdout, 'stderr': process.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error),
                    'stdout': '', 'stderr': ''}
        steps.append(step)
        return step

    build = run(['cargo', 'build', '--release', '--offline', '--locked', '--workspace',
                 '--manifest-path', str(ROOT / 'Cargo.toml')])
    planned = cases()
    results = []
    if build['exit_code'] == 0:
        implementations = {'java': ['java', '-jar', str(jar)],
                           'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
        for name, program, expected in planned:
            source = '(import (rnrs) (rnrs mutable-pairs)) ' + program
            path = output / (name + '.ss')
            path.write_text(source)
            actual = {language: run([*command, str(path)]) for language, command in implementations.items()}
            passed = all(step['exit_code'] == 0 and not step['stderr'] and step['stdout'] == expected
                         for step in actual.values())
            results.append({'id': name, 'source': source, 'expected': expected,
                            'actual': actual, 'passed': passed})
            print(f'{name}: {passed}', flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = len(results) == len(planned) and all(case['passed'] for case in results) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(results),
              'planned_tests': len(planned), 'passed': sum(case['passed'] for case in results),
              'cases': results, 'steps': steps, 'source_digests': before,
              'source_unchanged': unchanged, 'execution': context(),
              'jvm_reference': reference,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': f'当前 JVM 与 Rust CLI 的 {len(planned)} 组基础对象检查，覆盖数值身份、循环列表下标、宽向量相等以及字符串拼接的标量上限。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': len(results), 'passed': report['passed']}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
