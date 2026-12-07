#!/usr/bin/env python3
"""仅远端执行固定文法矩阵和可重放随机数值字符串的双VM差分。"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import random
import subprocess

from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from run_reader_lexical_review import scheme_string
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def corpus(samples, seed):
    entries = []
    prefixes = ['', '#e', '#i', '#b', '#o', '#d', '#x', '#e#x', '#x#i', '#e#e', '#x#d']
    bodies = ['0', '1', '9', 'a', 'f', '+1', '-0', '.5', '1.', '1e2', '1s-2', '1/2',
              '1/-2', '1_0', '1/0', '+inf.0', '+nan.0', '1|0', '1|2', '1|1048576',
              'a1', '.', '...']
    endings = ['', '|2', '|0', '|1048576', '+2i', '-i', '@0', '@#x1', '/2', '_0']
    for prefix, body, ending in itertools.product(prefixes, bodies, endings):
        entries.append((10, prefix + body + ending))
    rng = random.Random(seed)
    alphabet = '00112279abcdefiIesfdlESFDL+-./@|#_ \u0661\uff11'
    for index in range(samples):
        text = ''.join(rng.choice(alphabet) for _ in range(rng.randrange(1, 25)))
        if index % 3 == 0:
            text = rng.choice(prefixes) + text
        entries.append(([2, 8, 10, 16][index % 4], text))
    return list(dict.fromkeys(entries))


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--samples', type=int, default=8192)
    parser.add_argument('--seed', type=int, default=20261123)
    args = parser.parse_args()
    if not 0 <= args.samples <= 100000:
        parser.error('samples必须介于0与100000')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/numeric-grammar-review' / target.stem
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
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124,
                    'stdout': text(failure.stdout), 'stderr': text(failure.stderr), 'timed_out': True}
        steps.append(step)
        return step

    build = run(['cargo', 'build', '--release', '--offline', '--locked', '--workspace',
                 '--manifest-path', str(ROOT / 'Cargo.toml')])
    planned = corpus(args.samples, args.seed)
    digest = hashlib.sha256(json.dumps(planned, ensure_ascii=False).encode()).hexdigest()
    results = []
    if build['exit_code'] == 0:
        implementations = {'java': ['java', '-jar', str(jar)],
                           'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
        for start in range(0, len(planned), 64):
            batch = planned[start:start + 64]
            arguments = ' '.join(f'(cons {radix} {scheme_string(text)})' for radix, text in batch)
            source = ('(import (rnrs)) (begin (for-each (lambda (input) '
                      '(write (guard (c ((implementation-restriction-violation? c) \'restriction) '
                      '(else \'unexpected-condition)) '
                      '(let ((n (string->number (cdr input) (car input)))) '
                      '(if n (list \'accepted (number->string n)) \'invalid)))) (newline)) '
                      '(list ' + arguments + ')) (values))')
            path = output / f'batch-{start:06}.ss'
            path.write_text(source)
            actual = {name: run([*command, str(path)]) for name, command in implementations.items()}
            lines = {name: step['stdout'].splitlines() for name, step in actual.items()}
            complete = all(step['exit_code'] == 0 and not step['stderr']
                           and len(lines[name]) == len(batch) for name, step in actual.items())
            for offset, (radix, text) in enumerate(batch):
                observed = {name: values[offset] if offset < len(values) else None
                            for name, values in lines.items()}
                passed = complete and observed['java'] == observed['rust']
                passed = passed and observed['java'] != 'unexpected-condition'
                results.append({'radix': radix, 'text': text, **observed, 'passed': passed})
            if start % 1024 == 0:
                print(json.dumps({'executed': len(results), 'planned': len(planned),
                                  'failed': sum(not case['passed'] for case in results)}), flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    passed_count = sum(case['passed'] for case in results)
    success = len(results) == len(planned) and passed_count == len(planned) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(results),
              'planned_tests': len(planned), 'passed': passed_count, 'cases': results, 'steps': steps,
              'source_unchanged': unchanged, 'source_digests': before, 'execution': context(),
              'seed': args.seed, 'random_draws': args.samples, 'corpus_sha256': digest,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'jvm_reference': reference,
              'scope': '固定数值文法笛卡尔积和可重放随机字符串，逐项比较四基数string->number的拒绝、值表示和restriction；仅属有限差分，不是独立标准oracle或语言穷举。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': len(results), 'passed': passed_count,
                      'source_unchanged': unchanged}), flush=True)
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
