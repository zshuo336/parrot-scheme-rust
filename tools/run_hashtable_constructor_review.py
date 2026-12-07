#!/usr/bin/env python3
"""在指定远端对照公开hash过程域与内部eq/eqv构造器。"""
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
CASES = [
    ('false-hash', '(make-hashtable #f eq?)', True),
    ('false-hash-capacity', '(make-hashtable #f eq? 0)', True),
    ('numeric-hash', '(make-hashtable 1 eq?)', True),
    ('false-equiv', '(make-hashtable symbol-hash #f)', True),
    ('eq-internal', '(hashtable? (make-eq-hashtable))', False),
    ('eqv-internal', '(hashtable? (make-eqv-hashtable 0))', False),
]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    report_path = (ROOT / args.report).resolve()
    report_path.relative_to(ROOT / 'docs/evidence')
    if report_path.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/hashtable-constructor-review' / report_path.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk',
                             ROOT / '.runtime/compat' / reference['patch_sha256'])
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build_rust = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build_rust.returncode,
              'stdout': build_rust.stdout, 'stderr': build_rust.stderr}]
    records = []
    if build_rust.returncode == 0:
        for identity, body, rejects in CASES:
            source = '(import (rnrs)) ' + (
                '(guard (c ((assertion-violation? c) #t) (else (quote wrong))) '
                + body + ' #f)' if rejects else body)
            program = work / (identity + '.ss')
            program.write_text(source + '\n')
            row = {'id': identity, 'program': source, 'expected_values': ['#t']}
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
            row['passed'] = row['java'] == row['rust'] and all(
                row[k] is not None and row[k]['values'] == ['#t'] and row[k]['error'] is None
                for k in ['java', 'rust'])
            records.append(row)
    unchanged, parent_unchanged = before == source_digests(), frozen_unchanged()
    report = {
        'schema_version': 1,
        'success': len(records) == len(CASES) and all(r['passed'] for r in records)
                   and unchanged and parent_unchanged,
        'tests': len(records), 'passed': sum(r['passed'] for r in records),
        'cases': records, 'steps': steps, 'execution': context(),
        'source_digests': before, 'source_unchanged': unchanged,
        'frozen_source_unchanged': parent_unchanged, 'java_build': build,
        'java_reference_patch': reference,
        'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'scope': '公开make-hashtable的hash/equiv过程域及内部eq/eqv构造器六组双VM独立预期；不替代完整集合或工程验收。',
    }
    with report_path.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'passed', 'source_unchanged']},
                     ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
