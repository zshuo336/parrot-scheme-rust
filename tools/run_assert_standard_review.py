#!/usr/bin/env python3
"""远端独立核查assert的规范返回值与冻结JVM行为，保留失败原件。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_cli_artifacts import build_current_probe, current_cli_identity
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
IMPORTS = '(import (rnrs)) '
CASES = [
    ('integer', '(assert 42)', ['42']),
    ('boolean', '(assert #t)', ['#t']),
    ('empty-list', "(assert '())", ['()']),
    ('string', '(assert "value")', ['"value"']),
    ('pair-identity', '(let ((x (list 1))) (eq? (assert x) x))', ['#t']),
    ('once', '(let ((n 0)) (let ((v (assert (begin (set! n (+ n 1)) 42)))) (list v n)))', ['(42 1)']),
    ('false-condition', '(guard (c ((condition? c) (list (assertion-violation? c) (message-condition? c) (condition-irritants c)))) (assert (= 1 2)))', ['(#t #t ((= 1 2)))']),
    ('who-observation', '(guard (c ((condition? c) (who-condition? c))) (assert #f))', None),
    ('missing-operand', "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '(assert) (environment '(rnrs))) #f)", ['#t']),
    ('extra-operand', "(guard (c ((syntax-violation? c) #t) (else #f)) (eval '(assert #t #t) (environment '(rnrs))) #f)", ['#t']),
]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--java-patch', type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/assert-standard-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = None
    reference_patch = None
    if args.java_patch:
        from jvm_reference_patch import prepare
        reference_patch = prepare(args.java_patch, work / 'jvm-sources')
        baseline = json.loads((ROOT / 'compat/java-baseline.json').read_bytes())
        baseline['source_files'] = reference_patch['source_digests']
        java_cp, build, sources = build_java(Path(reference_patch['source_root']), baseline,
                                             ROOT / '.env/jdk', work / 'runtime')
    else:
        reference = current_cli_identity(ROOT)
        java_cp, build = build_current_probe(ROOT, work, reference)
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=600)
    steps = [{'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr}]
    records = []
    if run.returncode == 0:
        for identity, body, expected in CASES:
            program = work / (identity + '.ss')
            prefix = '(import (rnrs) (rnrs eval)) ' if identity.endswith('-operand') else IMPORTS
            program.write_text(prefix + body + '\n')
            record = {'id': identity, 'program': prefix + body, 'expected_values': expected}
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', java_cp, 'JavaProbe']),
                ('rust', [str(ROOT / '.env/target/debug/scheme-probe')]),
            ]:
                argv = [*executable, str(program)]
                result = subprocess.run(argv, cwd=ROOT, text=True, capture_output=True, timeout=30)
                step = {'command': argv, 'exit_code': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr}
                steps.append(step)
                try:
                    observed = parse_probe(result.stdout) if result.returncode == 0 else None
                except ValueError:
                    observed = None
                record[implementation] = observed
                record[implementation + '_standard_passed'] = (observed is not None and
                    (expected is None or (observed['values'] == expected and observed['error'] is None)))
            record['equivalent'] = record['java'] is not None and record['java'] == record['rust']
            records.append(record)
    if reference_patch:
        from jvm_reference_patch import frozen_unchanged as parent_unchanged
        frozen_unchanged = parent_unchanged() and all(
            hashlib.sha256((sources / name).read_bytes()).hexdigest() == digest
            for name, digest in baseline['source_files'].items())
    else:
        frozen_unchanged = reference == current_cli_identity(ROOT)
    unchanged = before == source_digests()
    report = {'schema_version': 1, 'success': len(records) == len(CASES) and unchanged and frozen_unchanged
              and all(r['equivalent'] and r['java_standard_passed'] and r['rust_standard_passed'] for r in records),
              'tests': len(records), 'standard_cases': sum(r['expected_values'] is not None for r in records),
              'java_standard_passed': sum(r['expected_values'] is not None and r['java_standard_passed'] for r in records),
              'rust_standard_passed': sum(r['expected_values'] is not None and r['rust_standard_passed'] for r in records),
              'equivalent': sum(r['equivalent'] for r in records), 'cases': records, 'steps': steps,
              'execution': context(), 'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen_unchanged, 'java_build': build,
              'java_reference_patch': reference_patch,
              'jvm_reference': reference,
              'normative_quote': 'If <expression> returns a true value, that value is returned from the assert expression.',
              'normative_url': 'https://www.r6rs.org/final/html/r6rs/r6rs-Z-H-14.html',
              'scope': 'assert十个独立场景；九项规范返回/条件/语法检查及一项who条件的跨实现观察。who有无不作为R6RS强制要求；错误分支irritant是项目已有合同。失败真实保留，不覆盖既有通过批次。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'standard_cases', 'java_standard_passed', 'rust_standard_passed', 'equivalent', 'source_unchanged', 'frozen_source_unchanged']}, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
