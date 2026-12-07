#!/usr/bin/env python3
"""仅在指定远端核对库导入文法、版本约束验证及无副作用拒绝。"""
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
    for identity, spec in [
        ('nested-direct', '(for (for (rnrs) run) run)'),
        ('nested-prefix', '(prefix (for (rnrs) run) p:)'),
        ('nested-only', '(only (for (rnrs) run) +)'),
        ('nested-except', '(except (for (rnrs) run) +)'),
        ('nested-rename', '(rename (for (rnrs) run) (+ plus))'),
        ('nested-empty-phase', '(only (for (rnrs)))'),
    ]:
        rows.append((identity, f'(import {spec}) (display 99)', [], 'library', ''))
        rows.append((identity + '-environment',
                     '(import (rnrs) (rnrs eval)) '
                     '(guard (c ((assertion-violation? c) \'assertion) (else \'wrong)) '
                     f'(environment \'{spec}) (display 99) \'accepted)',
                     ['assertion'], None, ''))
    for identity, spec in [
        ('outer-for', '(for (rnrs) run)'),
        ('outer-for-prefixed', '(for (prefix (rnrs) p:) run)'),
    ]:
        expression = '(p:+ 40 2)' if 'prefixed' in identity else '(+ 40 2)'
        rows.append((identity, f'(import {spec}) {expression}', ['42'], None, ''))
        rows.append((identity + '-environment',
                     '(import (rnrs) (rnrs eval)) '
                     f'(eval \'{expression} (environment \'{spec}))',
                     ['42'], None, ''))
    rows.append(('empty-phase-no-runtime-effect',
                 '(library (quiet) (export) (import (rnrs)) (display 99)) '
                 '(import (rnrs) (for (quiet))) 42', ['42'], None, ''))
    declarations = ('(library (sample (1)) (export answer) (import (rnrs)) (define answer 1)) '
                    '(library (sample (2)) (export answer) (import (rnrs)) (define answer 2)) ')
    for identity, constraint, expected in [
        ('version-highest', '', '2'),
        ('version-exact', '(1)', '1'),
        ('version-and', '(and ((>= 1)) ((<= 1)))', '1'),
        ('version-or', '(or (1) (2))', '2'),
        ('version-not', '(not (2))', '1'),
    ]:
        rows.append((identity, declarations + f'(import (rnrs) (sample {constraint})) answer',
                     [expected], None, ''))
    for identity, constraint in [
        ('invalid-operator', '(bogus)'),
        ('invalid-subversion', '((bogus 1))'),
        ('false-and-still-validates', '(and (999) (bogus))'),
        ('true-or-still-validates', '(or () (bogus))'),
    ]:
        for library, prefix in [('rnrs', ''), ('sample', declarations)]:
            rows.append((identity + '-' + library,
                         prefix + f'(import ({library} {constraint})) (display 99)',
                         [], 'library', ''))
    versioned = ('(library (versioned (6)) (export answer) (import (rnrs)) '
                 '(define answer 42)) ')
    for count in [0, 1, 124, 125, 126, 127, 128, 129]:
        for shape in ['version', 'component']:
            constraint = ('(and ' * count + '(6)' + ')' * count if shape == 'version'
                          else '(' + '(and ' * count + '6' + ')' * count + ')')
            allowed = count <= 125
            for library, prefix, expression in [('rnrs', '', '(+ 40 2)'),
                                                 ('versioned', versioned, 'answer')]:
                rows.append((f'{shape}-depth-{count}-{library}',
                             prefix + f'(import ({library} {constraint})) {expression}',
                             ['42'] if allowed else [], None if allowed else 'restriction', ''))
            rows.append((f'{shape}-depth-{count}-dynamic-environment',
                         '(import (rnrs) (rnrs eval)) '
                         '(guard (c ((implementation-restriction-violation? c) \'restriction) '
                         '((assertion-violation? c) \'assertion) (else \'wrong)) '
                         f'(let loop ((i {count}) (constraint \'{("(6)" if shape == "version" else "6")})) '
                         '(if (= i 0) '
                         f'(environment (list \'rnrs {("constraint" if shape == "version" else "(list constraint)")})) '
                         '(loop (- i 1) (list \'and constraint)))) \'accepted)',
                         ['accepted' if count <= 126 else 'restriction'], None, ''))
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
    work = ROOT / '.env/library-resolution-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'),
                        work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk',
                                 ROOT / '.runtime/compat' / reference['patch_sha256'])
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    planned, records = cases(), []
    if build.returncode == 0:
        for identity, source, values, error, output in planned:
            program = work / (identity + '.ss')
            program.write_text(source + '\n')
            expected = {'output': output, 'values': values, 'error': error, 'exit_status': None}
            row = {'id': identity, 'program': source, 'expected': expected}
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                argv = [*executable, str(program)]
                run = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True, timeout=30)
                steps.append({'command': argv, 'exit_code': run.returncode,
                              'stdout': run.stdout, 'stderr': run.stderr})
                try:
                    row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
                except ValueError:
                    row[implementation] = None
            row['passed'] = all(row[k] == expected for k in ['java', 'rust'])
            records.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = {'schema_version': 1, 'execution': context(),
              'success': len(records) == len(planned) and all(r['passed'] for r in records)
              and unchanged and frozen, 'tests': len(planned), 'executed': len(records),
              'passed': sum(r['passed'] for r in records), 'cases': records, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'java_build': java_build,
              'java_reference_patch': reference,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '公开导入文法的for层级、空阶段不调用库、最高匹配版本选择、and/or非短路验证，'
                       '以及版本/分量约束0/1/124/125/126/127/128/129层在标准库、用户库和动态环境中的错误分类；'
                       '直接源码由Reader的128层结构限制先拒绝，动态环境在运行时构造数据以核对捕获与转换边界；'
                       '独立预期同时核对返回值、错误码及拒绝前零输出，不替代全部库和阶段语义。'}
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'executed', 'passed']}))
    for row in records:
        if not row['passed']:
            print(json.dumps(row, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
