#!/usr/bin/env python3
"""远端核对临时标识符与用户同名标识符的隔离及宏展开卫生。"""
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


CASES = [
    ('public-procedures',
     '(map procedure? (list identifier? bound-identifier=? free-identifier=? syntax->datum '
     'datum->syntax generate-temporaries make-variable-transformer syntax-violation))',
     '(#t #t #t #t #t #t #t #t)'),
    ('syntax-violation-condition',
     '(guard (c ((syntax-violation? c) '
     '(list (condition-who c) (condition-message c) (syntax-violation-form c)))) '
     '(syntax-violation \'macro "bad syntax" \'(macro x)))',
     '(macro "bad syntax" (macro x))'),
    ('unbound-user-name',
     "(let ((t (car (generate-temporaries '(x))))) "
     "(list (bound-identifier=? t #'temporary-1) (free-identifier=? t #'temporary-1)))",
     '(#f #f)'),
    ('bound-user-name',
     "(let ((temporary-1 42)) (let ((t (car (generate-temporaries '(x))))) "
     "(list (bound-identifier=? t #'temporary-1) (free-identifier=? t #'temporary-1))))",
     '(#f #f)'),
    ('list-names',
     "(let ((ts (generate-temporaries '(x y z))) "
     "(users (list #'temporary-1 #'temporary-2 #'temporary-3))) "
     "(map (lambda (t u) (list (bound-identifier=? t u) (free-identifier=? t u))) ts users))",
     '((#f #f) (#f #f) (#f #f))'),
    ('self-identity',
     "(let ((t (car (generate-temporaries #'(x))))) "
     '(list (identifier? t) (bound-identifier=? t t) (free-identifier=? t t)))',
     '(#t #t #t)'),
    ('across-calls',
     "(let* ((a (car (generate-temporaries '(x)))) (b (car (generate-temporaries '(x))))) "
     '(list (bound-identifier=? a b) (free-identifier=? a b)))', '(#f #f)'),
    ('template-free-reference',
     '(define temporary-2 42) '
     '(define-syntax m (lambda (stx) (with-syntax (((t) (generate-temporaries \'(x)))) '
     "#'(let ((t 7)) temporary-2)))) (m)", '42'),
    ('template-input-reference',
     '(define-syntax m (lambda (stx) (syntax-case stx () ((_ e) '
     "(with-syntax (((t) (generate-temporaries #'(e)))) #'(let ((t 7)) e)))))) "
     '(let ((temporary-2 42)) (m temporary-2))', '42'),
    ('invalid-list-and-recovery',
     "(list (guard (c ((assertion-violation? c) #t)) (generate-temporaries '(x . y))) "
     "(length (generate-temporaries #'(x y))) (length (generate-temporaries '())))",
     '(#t 2 0)'),
    ('context-roundtrip',
     "(let* ((t (car (generate-temporaries '(x)))) (u (datum->syntax t (syntax->datum t)))) "
     '(list (bound-identifier=? t u) (free-identifier=? t u)))', '(#t #t)'),
    ('context-alternate-name',
     "(let* ((t (car (generate-temporaries '(x)))) (u (datum->syntax t 'user))) "
     "(list (bound-identifier=? u #'user) (free-identifier=? u #'user)))", '(#f #t)'),
    ('context-repeated-name',
     "(let* ((t (car (generate-temporaries '(x)))) "
     "(a (datum->syntax t 'other)) (b (datum->syntax t 'other))) "
     '(list (bound-identifier=? a b) (free-identifier=? a b)))', '(#t #t)'),
]


def main():
    if Path.cwd() != ROOT:
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--include-implicit', action='store_true',
                        help='同时核对无import的默认宿主环境，保留显式R6RS程序测试')
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/temporary-identity-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', work / 'java-build')
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [dict(command=command, exit_code=build.returncode, stdout=build.stdout, stderr=build.stderr)]
    if build.returncode:
        raise SystemExit(build.stderr)
    binary = ROOT / '.env/target/debug/scheme-probe'
    results = []
    cases = [(identity, '(import (rnrs)) ' + body, value) for identity, body, value in CASES]
    if args.include_implicit:
        cases.extend(('implicit/' + identity, body, value) for identity, body, value in CASES)
    for identity, source, value in cases:
        expected = dict(output='', values=[value], error=None, exit_status=None)
        row = dict(id=identity, program=source, expected=expected)
        for language, prefix in [
            ('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe']),
            ('rust', [str(binary)]),
        ]:
            command = [*prefix, '/dev/stdin']
            run = subprocess.run(command, input=source, cwd=ROOT, capture_output=True, text=True, timeout=30)
            steps.append(dict(command=command, exit_code=run.returncode, stdout=run.stdout, stderr=run.stderr))
            row[language] = parse_probe(run.stdout) if run.returncode == 0 else None
        row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
        results.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = dict(schema_version=1, tests=len(results), passed=sum(row['passed'] for row in results),
                  success=all(row['passed'] for row in results) and unchanged and frozen,
                  cases=results, steps=steps, source_digests=before, source_unchanged=unchanged,
                  frozen_source_unchanged=frozen, java_reference_patch=reference, java_build=java_build,
                  binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(), execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  include_implicit=args.include_implicit,
                  scope='临时标识符唯一性、用户同名隔离、上下文往返、模板与输入卫生、公开过程、语法异常及非法列表后恢复；显式和默认宿主环境分别记录，不代替完整语法对象验收。')
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps(dict(success=report['success'], tests=len(results), passed=report['passed'],
                         failures=[row for row in results if not row['passed']]), ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
