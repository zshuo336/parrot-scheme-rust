#!/usr/bin/env python3
"""远端独立核对记录生成身份；每项同时检查规范预期及双实现观察。"""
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


def anonymous(field='x'):
    return "'(let () (define-record-type t (nongenerative) (fields " + field + ")) (record-type-descriptor t))"


CASES = [
    ('procedural-generative',
     "(eq? (make-record-type-descriptor 't #f #f #f #f '#()) "
     "(make-record-type-descriptor 't #f #f #f #f '#()))", '#f'),
    ('syntactic-generative-repeated-call',
     '(let () (define (fresh) (define-record-type t (fields x)) '
     '(record-type-descriptor t)) (eq? (fresh) (fresh)))', '#f'),
    ('anonymous-repeated-call',
     '(let () (define (shared) (define-record-type t (nongenerative) (fields x)) '
     '(record-type-descriptor t)) (eq? (shared) (shared)))', '#t'),
    ('anonymous-distinct-occurrences',
     '(let ((a (let () (define-record-type t (nongenerative) (fields x)) '
     '(record-type-descriptor t))) '
     '(b (let () (define-record-type t (nongenerative) (fields x)) '
     '(record-type-descriptor t)))) (eq? a b))', '#f'),
    ('anonymous-separate-eval',
     "(let ((env (environment '(rnrs)))) (eq? (eval " + anonymous() + ' env) '
     '(eval ' + anonymous() + ' env)))', '#f'),
    ('anonymous-eval-distinct-field-shape',
     "(let* ((env (environment '(rnrs))) (a (eval " + anonymous() + ' env)) '
     '(b (eval ' + anonymous('y') + ' env))) '
     '(list (eq? a b) (record-type-field-names a) (record-type-field-names b)))',
     '(#f #(x) #(y))'),
    ('explicit-separate-eval',
     "(let* ((env (environment '(rnrs))) "
     "(source '(let () (define-record-type t (nongenerative stable-eval) (fields x)) "
     '(record-type-descriptor t)))) (eq? (eval source env) (eval source env)))', '#t'),
    ('anonymous-macro-distinct-expansions',
     '(let () (define-syntax r (syntax-rules () ((_ name) '
     '(define-record-type name (nongenerative) (fields x))))) (r a) (r b) '
     '(eq? (record-type-descriptor a) (record-type-descriptor b)))', '#f'),
]


def main():
    if Path.cwd() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/record-identity-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', ROOT / '.runtime/compat' / reference['patch_sha256'])
    build_command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(build_command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    records, steps = [], [{'command': build_command, 'exit_code': build.returncode,
                          'stdout': build.stdout, 'stderr': build.stderr}]
    binary = ROOT / '.env/target/debug/scheme-probe'
    if build.returncode != 0:
        raise SystemExit(build.stderr)
    binary_sha256 = hashlib.sha256(binary.read_bytes()).hexdigest()
    for identity, body, value in CASES:
        source = '(import (rnrs) (rnrs eval)) ' + body
        program = work / (identity + '.ss')
        program.write_text(source + '\n')
        expected = {'output': '', 'values': [value], 'error': None, 'exit_status': None}
        row = {'id': identity, 'program': source, 'expected': expected}
        for implementation, executable in [
            ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
            ('rust', [str(binary)]),
        ]:
            command = [*executable, str(program)]
            run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=30)
            steps.append({'command': command, 'exit_code': run.returncode,
                          'stdout': run.stdout, 'stderr': run.stderr})
            try:
                row[implementation] = parse_probe(run.stdout) if run.returncode == 0 else None
            except ValueError:
                row[implementation] = None
        row['passed'] = all(row[k] == expected for k in ['java', 'rust'])
        records.append(row)
    unchanged = before == source_digests()
    frozen = frozen_unchanged()
    report = {'schema_version': 1,
              'success': all(row['passed'] for row in records) and unchanged and frozen,
              'tests': len(records), 'passed': sum(row['passed'] for row in records),
              'cases': records, 'steps': steps, 'java_build': java_build,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen, 'java_reference_patch': reference,
              'binary_sha256': binary_sha256,
              'execution': context(),
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': '过程生成、语法生成、匿名与显式nongenerative、同代码重复执行、独立eval及宏展开八组身份预期；不证明跨VM序列化或完整记录符合性。'}
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({'success': report['success'], 'tests': report['tests'],
                      'passed': report['passed'],
                      'failures': [row for row in records if not row['passed']]}, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
