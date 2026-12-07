#!/usr/bin/env python3
"""指定远端核对三种宏路径的列表转义与向量模板边界。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = (Path.home() / 'parrot/lang/scheme')
sys.path.insert(0, str(ROOT / 'tools'))
from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests


def cases():
    for route in ['direct', 'derived', 'syntax-case']:
        for identity, pattern, template, argument, value in [
            ('vector-head', 'x', '#(... x)', '41', None),
            ('nested-vector-head', 'x', "'(#(... x))", '41', None),
            ('list-escape', 'x', "'(... (x ... ...))", '41', '(41 ... ...)'),
            ('escaped-vector', 'x', "'(... #(x ...))", '41', '#(41 ...)'),
            ('vector-repeat', '(x ...)', "'#(x ...)", '(1 2)', '#(1 2)'),
        ]:
            if route == 'syntax-case':
                transformer = ('(lambda (stx) (syntax-case stx () ((_ ' + pattern
                               + ') (syntax ' + template + '))))')
            else:
                transformer = '(syntax-rules () ((_ ' + pattern + ') ' + template + '))'
                if route == 'derived':
                    transformer = '(let () ' + transformer + ')'
            source = '(import (rnrs)) (define-syntax m ' + transformer + ') '
            source += '42' if value is None else '(m ' + argument + ')'
            yield route + '/' + identity, source, value


def main():
    if Path.cwd() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖旧报告')
    work = ROOT / '.env/template-boundary-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', ROOT / '.runtime/compat' / reference['patch_sha256'])
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    if build.returncode:
        raise SystemExit(build.stderr)
    binary = ROOT / '.env/target/debug/scheme-probe'
    records = []
    for identity, source, value in cases():
        expected = {'output': '', 'values': [] if value is None else [value],
                    'error': 'syntax' if value is None else None, 'exit_status': None}
        row = {'id': identity, 'program': source, 'expected': expected}
        for implementation, executable in [
            ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
            ('rust', [str(binary)]),
        ]:
            command = [*executable, '/dev/stdin']
            run = subprocess.run(command, input=source, cwd=ROOT,
                                 capture_output=True, text=True, timeout=30)
            steps.append({'command': command, 'case_id': identity,
                          'implementation': implementation, 'exit_code': run.returncode,
                          'stdout': run.stdout, 'stderr': run.stderr})
            try:
                row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
            except ValueError:
                row[implementation] = None
        row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
        records.append(row)
    unchanged = before == source_digests()
    frozen = frozen_unchanged()
    report = {'schema_version': 1,
              'success': all(row['passed'] for row in records) and unchanged and frozen,
              'tests': len(records), 'passed': sum(row['passed'] for row in records),
              'failed': sum(not row['passed'] for row in records),
              'cases': records, 'steps': steps, 'java_build': java_build,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'java_reference_patch': reference,
              'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'execution': context(),
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '直接规则、表达式生成规则、syntax-case三路径各五组独立预期，区分列表省略号转义、合法向量重复、转义内向量与非法向量首省略号；不替代完整宏及阶段符合性。'}
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'failed']}))
    print(json.dumps([row for row in records if not row['passed']], ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
