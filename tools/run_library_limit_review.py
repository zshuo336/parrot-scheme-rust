#!/usr/bin/env python3
"""在指定远端核对库依赖深度和累计解析工作上限。"""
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


def cases():
    rows = []
    for count in [1, 127, 128, 129]:
        declarations = []
        for index in range(count):
            if index + 1 == count:
                imports, body = '(rnrs)', '(define answer 42)'
            else:
                imports, body = f'(chain l{index + 1})', ''
            declarations.append(
                f'(library (chain l{index}) (export answer) (import {imports}) {body})')
        source = ' '.join(declarations) + ' (import (chain l0)) answer'
        rows.append((f'dependency-{count}', source,
                     ['42'] if count <= 128 else [], None if count <= 128 else 'restriction'))
    for declarations, spec in [(1, '(empty l0)'), (2, '(empty l0)'),
                               (1, '(for (empty l0) run)')]:
        for count in [10000 - declarations, 10001 - declarations]:
            source = (' '.join(f'(library (empty l{i}) (export) (import))'
                               for i in range(declarations))
                      + ' (import ' + ' '.join([spec] * count) + ') 42')
            valid = count + declarations <= 10000
            wrapper = '-phase' if spec.startswith('(for') else ''
            rows.append((f'resolution-work-declarations-{declarations}-imports-{count}{wrapper}', source,
                         ['42'] if valid else [], None if valid else 'restriction'))
    for count in [1024, 1025]:
        source = (' '.join(f'(library (declared l{i}) (export) (import))'
                           for i in range(count)) + ' (import) 42')
        rows.append((f'declarations-{count}', source,
                     ['42'] if count <= 1024 else [], None if count <= 1024 else 'library'))
    rows.append(('dynamic-environments-share-resolution-work',
                 '(import (rnrs) (rnrs eval)) '
                 '(let ((i 0)) '
                 '(guard (c ((implementation-restriction-violation? c) i)) '
                 "(let loop () (environment '(only (rnrs))) "
                 '(set! i (+ i 1)) (loop))))', ['4999'], None))
    return rows


def main():
    if Path.cwd().resolve() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--expanded-budget', action='store_true',
                        help='提高两端逻辑预算以抵达动态environment的固定解析上限')
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/library-limit-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'),
                        work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk',
                                 ROOT / '.runtime/compat' / reference['patch_sha256'])
    command = ['cargo', 'build', '--offline', '--locked', '--release', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    java_class, rust_probe = 'JavaProbe', ROOT / '.env/target/release/scheme-probe'
    probe_sources = {}
    if args.expanded_budget and build.returncode == 0:
        for name in ['PortReadLimitProbe.java', 'PortReadLimitProbe.rs']:
            probe_sources[name] = hashlib.sha256((ROOT / 'tools' / name).read_bytes()).hexdigest()
        for command in [
            [str(ROOT / '.env/jdk/bin/javac'), '--release', '11', '-cp', cp, '-d', str(work),
             str(ROOT / 'tools/PortReadLimitProbe.java')],
            ['cargo', 'build', '--offline', '--locked', '--release', '-p', 'parrot-scheme-rust', '--lib'],
            ['rustc', '--edition=2024', '-O', '--crate-name', 'library_limit_probe',
             str(ROOT / 'tools/PortReadLimitProbe.rs'), '--extern',
             f'parrot_scheme_rust={ROOT}/.env/target/release/libparrot_scheme_rust.rlib',
             '-L', f'dependency={ROOT}/.env/target/release/deps', '-o', str(work / 'rust-probe')],
        ]:
            run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
            steps.append({'command': command, 'exit_code': run.returncode,
                          'stdout': run.stdout, 'stderr': run.stderr})
            if run.returncode:
                break
        java_class, cp, rust_probe = 'PortReadLimitProbe', f'{work}:{cp}', work / 'rust-probe'
    planned, records = cases(), []
    if all(step['exit_code'] == 0 for step in steps):
        for identity, source, values, error in planned:
            path = work / (identity + '.ss')
            path.write_text(source + '\n')
            row = {'id': identity, 'program': source,
                   'expected': {'output': '', 'values': values, 'error': error, 'exit_status': None}}
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-Xmx1g', '-cp', cp, java_class]),
                ('rust', [str(rust_probe)]),
            ]:
                argv = [*executable, str(path)]
                try:
                    run = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True, timeout=120)
                    steps.append({'command': argv, 'exit_code': run.returncode,
                                  'stdout': run.stdout, 'stderr': run.stderr})
                    row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
                except (ValueError, subprocess.TimeoutExpired) as failure:
                    row[implementation] = {'probe_error': str(failure)}
            row['passed'] = all(row[k] == row['expected'] for k in ['java', 'rust'])
            records.append(row)
            print(json.dumps({k: row[k] for k in ['id', 'expected', 'java', 'rust', 'passed']}), flush=True)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = {'schema_version': 1, 'execution': context(),
              'success': len(records) == len(planned) and all(r['passed'] for r in records)
              and unchanged and frozen,
              'tests': len(planned), 'executed': len(records),
              'passed': sum(r['passed'] for r in records), 'cases': records, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'java_build': java_build,
              'java_reference_patch': reference,
              'expanded_budget': args.expanded_budget, 'probe_sources': probe_sources,
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '公开库依赖链128、声明检查1024及同解析环境累计10000工作边界，含外层for和动态environment；检查独立预期、错误分类和值，不替代全部库语义、任意深度安全或全域资源保证。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'executed', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
