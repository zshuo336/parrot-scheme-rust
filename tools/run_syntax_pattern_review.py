#!/usr/bin/env python3
"""远端对照syntax-case对循环和共享运行时输入的拒绝边界。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = (Path.home() / 'parrot/lang/scheme')
CASES = [
    ('cyclic-dotted-capture', '(a . rest)', '(eq? (syntax rest) x)', 'assertion'),
    ('cyclic-proper-mismatch', '(a)', '(quote matched)', 'assertion'),
    ('cyclic-constant-mismatch', '(2)', '(quote matched)', 'assertion'),
    ('cyclic-repetition', '(a ...)', '(quote matched)', 'assertion'),
    ('cyclic-wildcard', '_', '(quote matched)', 'matched'),
    ('cyclic-variable', 'a', '(eq? (syntax a) x)', '#t'),
]


def cases():
    rows = []
    for name, pattern, result, expected in CASES:
        rows.append((name,
            '(let ((x (list 1))) (set-cdr! x x) '
            '(guard (c ((assertion-violation? c) (quote assertion)) (else (quote other))) '
            f'(syntax-case x () ({pattern} {result}) (_ (quote no)))))', [expected]))
    rows.extend([
        ('shared-dotted-input',
         '(let ((tail (list 2 3))) (let ((x (cons 1 tail))) '
         '(syntax-case x () ((a . rest) (eq? (syntax rest) tail)))))', ['#t']),
        ('dotted-atom-tail',
         '(syntax-case (cons 1 42) () ((a . rest) (syntax rest)))', ['42']),
        ('shared-vector-input',
         '(let ((tail (list 2 3))) (syntax-case (vector tail tail) () '
         '(#(a b) (eq? (syntax a) (syntax b)))))', ['#t']),
    ])
    return rows


def repetition_cases():
    rows = []
    for name, pattern in [
        ('two-list-repetitions', '(a ... b ...)'),
        ('two-vector-repetitions', '#(a ... b ...)'),
        ('two-dotted-repetitions', '(a ... b ... . tail)'),
        ('wildcard-then-repetition', '(_ ... b ...)'),
        ('separated-repetitions', '(a ... 1 b ...)'),
        ('nested-two-repetitions', '((a ... b ...))'),
    ]:
        rows.append((name, '(lambda (x) '
            f'(syntax-case x () ({pattern} (quote accepted)))) (quote not-rejected)', [], 'syntax'))
    rows.append(('unused-invalid-pattern',
        '(lambda (x) (syntax-case x () ((a ... b ...) (quote accepted)))) (quote not-rejected)',
        [], 'syntax'))
    rows.extend([
        ('one-repetition-with-suffix',
         '(syntax-case (quote (1 2 3)) () ((a ... b) (syntax->datum (syntax (a ... b)))))',
         ['(1 2 3)'], None),
        ('independent-nested-repetitions',
         '(syntax-case (quote ((1 2) (3 4))) () (((a ...) (b ...)) '
         '(syntax->datum (syntax ((a ...) (b ...))))))', ['((1 2) (3 4))'], None),
        ('nested-repetition-dimensions',
         '(syntax-case (quote ((1 2) () (3))) () (((a ...) ...) '
         '(syntax->datum (syntax ((a ...) ...)))))', ['((1 2) () (3))'], None),
    ])
    return rows


def rules_repetition_cases():
    rows = []
    for route in ['direct', 'derived']:
        for name, pattern in [
            ('list', '(_ (a ... b ...))'),
            ('vector', '(_ #(a ... b ...))'),
            ('dotted', '(_ (a ... b ... . tail))'),
            ('wildcard', '(_ (_ ... b ...))'),
            ('separated', '(_ (a ... 1 b ...))'),
            ('nested', '(_ ((a ... b ...)))'),
            ('root', '(_ a ... b ...)'),
        ]:
            transformer = f'(syntax-rules () ({pattern} (quote accepted)))'
            if route == 'derived':
                transformer = '(let () ' + transformer + ')'
            rows.append((route + '/' + name,
                f'(define-syntax m {transformer}) (quote not-rejected)', [], 'syntax'))
        for name, pattern, template, argument, expected in [
            ('suffix', '(_ (a ... b))', '(a ... b)', '(1 2 3)', '(1 2 3)'),
            ('independent', '(_ ((a ...) (b ...)))', '((a ...) (b ...))',
             '((1 2) (3 4))', '((1 2) (3 4))'),
            ('dimensions', '(_ ((a ...) ...))', '((a ...) ...)',
             '((1 2) () (3))', '((1 2) () (3))'),
        ]:
            transformer = f'(syntax-rules () ({pattern} (quote {template})))'
            if route == 'derived':
                transformer = '(let () ' + transformer + ')'
            rows.append((route + '/' + name,
                f'(define-syntax m {transformer}) (m {argument})', [expected], None))
    return rows


def object_cases():
    rows = []
    for operation in ['syntax->datum', 'datum->syntax']:
        for kind, constructor in [('list', '(list v)'), ('vector', '(vector v)')]:
            for depth in [126, 128, 129, 256]:
                call = (f'({operation} v)' if operation == 'syntax->datum'
                        else f'({operation} (syntax anchor) v)')
                source = (f'(let loop ((n {depth}) (v (quote x))) '
                          f'(if (= n 0) (guard (c '
                          '((implementation-restriction-violation? c) (quote restriction)) '
                          '((assertion-violation? c) (quote assertion)) '
                          f'(else (quote other))) {call} (quote accepted)) '
                          f'(loop (- n 1) {constructor})))')
                rows.append((operation + '/' + kind + '/' + str(depth), source,
                             ['accepted' if depth <= 128 else 'restriction'], None))
    return rows


def main():
    if Path.cwd().resolve() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--repetitions', action='store_true')
    parser.add_argument('--rules', action='store_true')
    parser.add_argument('--objects', action='store_true')
    args = parser.parse_args()
    if sum([args.repetitions, args.rules, args.objects]) > 1:
        parser.error('专项模式只能选择一种')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/syntax-pattern-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    sources = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk', work / 'runtime')
    build = subprocess.run(['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe'],
                           capture_output=True, text=True, timeout=600)
    records = []
    selected = (object_cases() if args.objects else rules_repetition_cases() if args.rules else repetition_cases()
                if args.repetitions else [(*row, None) for row in cases()])
    if build.returncode == 0:
        for name, body, values, error in selected:
            source = '(import (rnrs) (rnrs mutable-pairs)) ' + body
            path = work / (name.replace('/', '-') + '.ss')
            path.write_text(source)
            expected = {'output': '', 'values': values, 'error': error, 'exit_status': None}
            observed = {}
            for language, command in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                result = subprocess.run(command + [str(path)], capture_output=True, text=True, timeout=30)
                try:
                    parsed = parse_probe(result.stdout) if result.returncode == 0 else None
                except ValueError:
                    parsed = None
                observed[language] = {'result': parsed, 'exit_code': result.returncode,
                                      'stdout': result.stdout, 'stderr': result.stderr,
                                      'passed': parsed == expected}
            records.append({'name': name, 'source': source, 'expected': expected,
                            'observed': observed, 'passed': all(r['passed'] for r in observed.values())})
    unchanged, frozen = sources == source_digests(), frozen_unchanged()
    report = {'schema_version': 1, 'tests': len(selected), 'executed': len(records),
              'passed': sum(row['passed'] for row in records), 'cases': records,
              'success': len(records) == len(selected) and all(row['passed'] for row in records)
              and unchanged and frozen, 'source_digests': sources, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'execution': context(), 'java_build': java_build,
              'java_reference_patch': reference, 'build_exit_code': build.returncode,
              'build_stdout': build.stdout, 'build_stderr': build.stderr,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': ('syntax->datum与datum->syntax动态构造列表/vector四个深度的十六组独立预期；固定结构深度限额及错误后继续，不代替全域OOM或全部宏卫生。'
                        if args.objects else
                        '直接与计算syntax-rules各七个非法重复模式及三个合法嵌套/后缀对照，共二十组双VM预期。'
                        if args.rules else
                        'syntax-case单序列重复子模式的七个静态拒绝及三个合法嵌套/后缀对照双VM预期。'
                        if args.repetitions else
                        'syntax-case对循环pair的三种非重复分解、重复模式及不分解模式，以及共享无环/点尾/vector九组双VM预期；不替代全部卫生宏验收。')}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'executed', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
