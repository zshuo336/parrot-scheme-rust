#!/usr/bin/env python3
"""在指定远端核对打印深度、UTF16固有限额及无外部表示的值。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from jvm_cli_artifacts import current_cli_identity
from run_update_regression import source_digests

ROOT = (Path.home() / 'parrot/lang/scheme')


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases():
    rows = []
    for operation in ['put-datum', 'write', 'display']:
        for shape, wrap, width in [('list', '(list x)', 2),
                                   ('vector', '(vector x)', 3),
                                   ('dotted', '(cons x 1)', 6)]:
            for depth in [128, 129, 256, 4096]:
                value = (f'(let loop ((n {depth}) (x 0)) '
                         f'(if (= n 0) x (loop (- n 1) {wrap})))')
                call = f'({operation} p {value})' if operation == 'put-datum' else f'({operation} {value} p)'
                rows.append((f'{operation}-{shape}-{depth}', call, str(1 + width * depth) + '\n'))
    for label, operation, count, character, expected in [
        ('bmp-byte-boundary', 'write', 349526, '#\\x4e2d', 349528),
        ('bmp-near-utf16-boundary', 'display', 1048575, '#\\x4e2d', 1048575),
        ('ascii-write-boundary', 'write', 1048574, '#\\a', 1048576),
        ('ascii-write-over', 'write', 1048575, '#\\a', None),
        ('supplementary-boundary', 'write', 524287, '#\\x1f600', 524289),
        ('supplementary-over', 'write', 524288, '#\\x1f600', None),
    ]:
        call = f'({operation} (make-string {count} {character}) p)'
        rows.append((label, call, str(expected) + '\n' if expected is not None else '(assertion 0)\n'))
    rows.extend([
        ('empty-symbol', '(put-datum p (string->symbol ""))', '(assertion 0)\n'),
        ('shared-acyclic', '(let ((x (list 1 2))) (put-datum p (vector x x)))', '14\n'),
        ('cyclic-list', '(let ((x (list 1))) (set-cdr! x x) (put-datum p x))', '(assertion 0)\n'),
        ('cyclic-vector', '(let ((x (vector 1))) (vector-set! x 0 x) (put-datum p x))', '(assertion 0)\n'),
    ])
    return [(name,
             '(import (rnrs) (rnrs mutable-pairs)) '
             '(let-values (((p get) (open-string-output-port))) '
             '(guard (e ((assertion-violation? e) (list (quote assertion) (string-length (get)))) '
             '          (else (quote other))) '
             f'{call} (string-length (get))))', expected)
            for name, call, expected in rows]


def main():
    if Path.cwd().resolve() != ROOT:
        raise SystemExit('只允许在指定远端项目执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    directory = ROOT / '.env/printer-review' / destination.stem
    directory.mkdir(parents=True, exist_ok=False)
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    before = source_digests()
    build_command = ['cargo', 'build', '--offline', '--locked', '--release', '-p', 'parrot-scheme-rust-cli']
    build = subprocess.run(build_command, capture_output=True, text=True, timeout=600)
    commands = {'java': ['java', '-jar', str(jar)],
                'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
    records = []
    planned = cases()
    if build.returncode == 0:
        for name, source, expected in planned:
            path = directory / (name + '.ss')
            path.write_text(source)
            observed = {}
            for implementation, prefix in commands.items():
                try:
                    result = subprocess.run(prefix + [str(path)], capture_output=True,
                                            text=True, timeout=90)
                    observed[implementation] = {
                        'exit_code': result.returncode, 'stdout': result.stdout,
                        'stderr': result.stderr,
                        'passed': result.returncode == 0 and result.stdout == expected and not result.stderr,
                    }
                except subprocess.TimeoutExpired:
                    observed[implementation] = {'exit_code': 124, 'passed': False}
            passed = all(value['passed'] for value in observed.values())
            records.append({'name': name, 'source': source, 'expected_output': expected,
                            'observed': observed, 'passed': passed})
            print(f'{name}: {passed}', flush=True)
    unchanged = before == source_digests()
    frozen = reference == current_cli_identity(ROOT)
    report = {'schema_version': 1, 'execution': context(), 'source_digests': before,
              'source_unchanged': unchanged, 'frozen_source_unchanged': frozen,
              **reference,
              'rust_binary_sha256': sha(Path(commands['rust'][0])) if build.returncode == 0 else None,
              'build': {'command': build_command, 'exit_code': build.returncode,
                        'stdout': build.stdout, 'stderr': build.stderr},
              'tests': len(planned), 'executed': len(records),
              'passed': sum(row['passed'] for row in records), 'cases': records,
              'success': build.returncode == 0 and len(records) == len(planned)
              and all(row['passed'] for row in records) and unchanged and frozen,
              'tool_sha256': sha(Path(__file__)),
              'scope': '46组真实双CLI独立预期：三打印入口、三容器形态、四动态深度、UTF16固有限额、共享无环、循环及空符号；错误时内存端口零写入。不替代全部打印或OOM验收。'}
    with destination.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'executed', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
