#!/usr/bin/env python3
"""远端核对条件工厂的错误载荷、域与未捕获错误码，不以guard真值代替完整观察。"""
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
    ('accessor-payload',
     '(guard (c (else (list (assertion-violation? c) (who-condition? c) '
     '(if (who-condition? c) (condition-who c) #f) (condition-message c) '
     '(condition-irritants c)))) '
     '(condition-accessor (record-type-descriptor &message) #f))',
     ['(#t #t condition-accessor "Expected procedure" (#f))'], None),
    ('accessor-invalid-procedure',
     '(condition-accessor (record-type-descriptor &message) #f)', [], 'uncaught'),
    ('predicate-invalid-type', '(condition-predicate #f)', [], 'assertion'),
    ('accessor-invalid-type-first', '(condition-accessor #f #f)', [], 'assertion'),
    ('components-invalid-condition', '(simple-conditions #f)', [], 'assertion'),
    ('compound-invalid-condition', '(condition #f)', [], 'assertion'),
    ('field-invalid-condition', '(condition-message #f)', [], 'assertion'),
    ('generated-accessor-invalid-condition',
     '((condition-accessor (record-type-descriptor &message) values) #f)', [], 'assertion'),
    ('empty-compound-and-total-predicate',
     '(let ((p (condition-predicate (record-type-descriptor &condition)))) '
     '(list (condition? (condition)) (p (condition)) (p #f) (p (make-warning))))',
     ['(#t #f #f #t)'], None),
    ('accessor-zero-values',
     '(call-with-values (lambda () '
     '((condition-accessor (record-type-descriptor &message) (lambda (r) (values))) '
     '(make-message-condition "x"))) list)', ['()'], None),
    ('accessor-multiple-values',
     '(call-with-values (lambda () '
     '((condition-accessor (record-type-descriptor &message) '
     '(lambda (r) (values (condition-message r) 42))) '
     '(make-message-condition "x"))) list)', ['("x" 42)'], None),
]
for identity, expression in [
    ('predicate-factory', '(condition-predicate)'),
    ('accessor-factory', '(condition-accessor)'),
    ('generated-predicate', '((condition-predicate (record-type-descriptor &message)))'),
    ('generated-accessor', '((condition-accessor (record-type-descriptor &message) values))'),
]:
    CASES.append((identity + '-arity', expression, [], 'arity'))

NONCONTINUABLE_CASES = []
for identity, returned, irritants in [
    ('zero', '(values)', '()'),
    ('one', '42', '(42)'),
    ('many', '(values 1 2 3)', '(1 2 3)'),
]:
    NONCONTINUABLE_CASES.append((identity,
        '(call/cc (lambda (escape) (with-exception-handler '
        '(lambda (c) (escape (list (non-continuable-violation? c) '
        '(message-condition? c) (if (message-condition? c) (condition-message c) #f) '
        '(irritants-condition? c) (if (irritants-condition? c) (condition-irritants c) #f)))) '
        '(lambda () (with-exception-handler (lambda (c) ' + returned + ') '
        '(lambda () (raise (quote original))))))))',
        ['(#t #t "Non-continuable exception handler returned" #t ' + irritants + ')'], None))

PARENT_CASES = []
for identity, clauses in [('plain', '(fields)'), ('sealed', '(sealed #t) (fields)'),
                          ('opaque', '(opaque #t) (fields x)'),
                          ('duplicate-field', '(fields x)')]:
    suffix = 'Expected condition record type descriptor'
    PARENT_CASES.append((identity + '-condition-parent',
        '(guard (c (else (let* ((m (condition-message c)) (n (string-length m))) '
        f'(list (assertion-violation? c) (string=? "{suffix}" '
        f'(substring m (max 0 (- n {len(suffix)})) n)))))) '
        f'(let () (define-record-type parent {clauses}) '
        '(define-condition-type &child parent make-child child? (x child-x)) #f))',
        ['(#t #t)'], None))
PARENT_CASES.append(('valid-condition-parent',
    '(let () (define-condition-type &parent &condition make-parent parent? (x parent-x)) '
    '(define-condition-type &child &parent make-child child? (y child-y)) '
    '(let ((c (make-child 41 42))) '
    '(list (condition? c) (parent? c) (child? c) (parent-x c) (child-y c))))',
    ['(#t #t #t 41 42)'], None))

TRANSCODER_CASES = []
for identity, codec, eol, count, character, expected in [
    ('utf8-boundary', 'utf-8-codec', 'none', 349525, '#\\x4e2d', '1048575'),
    ('utf8-over', 'utf-8-codec', 'none', 349526, '#\\x4e2d', 'restriction'),
    ('utf16-boundary', 'utf-16-codec', 'none', 524287, '#\\a', '1048576'),
    ('utf16-over', 'utf-16-codec', 'none', 524288, '#\\a', 'restriction'),
    ('crlf-boundary', 'utf-8-codec', 'crlf', 524288, '#\\newline', '1048576'),
    ('crlf-over', 'utf-8-codec', 'crlf', 524289, '#\\newline', 'restriction'),
    ('latin1-boundary', 'latin-1-codec', 'none', 1048575, '#\\a', '1048575'),
    ('utf16-empty', 'utf-16-codec', 'none', 0, '#\\a', '0'),
]:
    TRANSCODER_CASES.append((identity,
        '(guard (c ((implementation-restriction-violation? c) (quote restriction)) '
        '          (else (quote other))) '
        f'(bytevector-length (string->bytevector (make-string {count} {character}) '
        f'(make-transcoder ({codec}) (eol-style {eol})))) )', [expected], None))
TRANSCODER_CASES.append(('encoding-error-before-final-limit',
    '(guard (c ((i/o-encoding-error? c) (quote encoding)) (else (quote other))) '
    '(string->bytevector (string-append (make-string 524289 #\\newline) "\\x4e2d;") '
    '(make-transcoder (latin-1-codec) (eol-style crlf) (error-handling-mode raise))))',
    ['encoding'], None))

PORT_CASES = [
    ('memory-negative-position', '(set-port-position! (open-string-input-port "x") -1)', [], 'assertion'),
    ('memory-beyond-position', '(guard (c ((i/o-invalid-position-error? c) (quote invalid))) '
     '(set-port-position! (open-string-input-port "x") 2))', ['invalid'], None),
]
TABLE_CASES = [
    ('missing-delete-during-update',
     '(let ((t (make-eqv-hashtable))) (hashtable-set! t 1 41) '
     '(hashtable-update! t 1 (lambda (v) (hashtable-delete! t 99) (+ v 1)) #f) '
     '(list (hashtable-size t) (hashtable-ref t 1 #f)))', ['(1 42)'], None),
    ('missing-delete-during-equivalence',
     '(let ((t #f) (inside #f)) '
     '(set! t (make-hashtable (lambda (x) 0) (lambda (a b) '
     '(unless inside (set! inside #t) (hashtable-delete! t 99) (set! inside #f)) (= a b)))) '
     '(hashtable-set! t 1 42) (hashtable-ref t 1 #f))', ['42'], None),
    ('changed-value-during-update-rejected',
     '(let ((t (make-eqv-hashtable))) (hashtable-set! t 1 41) '
     '(guard (c ((assertion-violation? c) (hashtable-ref t 1 #f))) '
     '(hashtable-update! t 1 (lambda (v) (hashtable-set! t 1 99) 42) #f)))', ['99'], None),
    ('hash-bucket-enumeration',
     '(let ((t (make-hashtable (lambda (x) (mod x 2)) =))) '
     '(for-each (lambda (x) (hashtable-set! t x (* 10 x))) (quote (1 2 3))) '
     '(call-with-values (lambda () (hashtable-entries t)) list))',
     ['(#(1 3 2) #(10 30 20))'], None),
    ('removed-bucket-reappears-last',
     '(let ((t (make-hashtable (lambda (x) (mod x 2)) =))) '
     '(for-each (lambda (x) (hashtable-set! t x x)) (quote (1 2 3))) '
     '(hashtable-delete! t 1) (hashtable-delete! t 3) (hashtable-set! t 5 5) '
     '(hashtable-keys t))', ['#(2 5)'], None),
    ('immutable-clear-message',
     '(let ((t (hashtable-copy (make-eq-hashtable)))) '
     '(guard (c (else (let* ((m (condition-message c)) (n (string-length m))) '
     '(string=? "Cannot modify immutable hashtable" (substring m (max 0 (- n 33)) n))))) '
     '(hashtable-clear! t)))', ['#t'], None),
    ('immutable-clear-before-capacity',
     '(let ((t (hashtable-copy (make-eq-hashtable)))) '
     '(guard (c (else (let* ((m (condition-message c)) (n (string-length m))) '
     '(string=? "Cannot modify immutable hashtable" (substring m (max 0 (- n 33)) n))))) '
     '(hashtable-clear! t -1)))', ['#t'], None),
]
for operation in ['hashtable-size', 'hashtable-mutable?', 'hashtable-keys',
                  'hashtable-equivalence-function', 'hashtable-hash-function', 'hashtable-copy']:
    TABLE_CASES.append((operation + '-immediate-domain', f'({operation} #f)', [], 'assertion'))

for kind, opener in [('string', '(open-string-input-port "x")'),
                     ('bytevector', '(open-bytevector-input-port #vu8(1))')]:
    for identity, count, expected, error in [
        ('at-limit', '1048576', ['"x"' if kind == 'string' else '#vu8(1)'], None),
        ('over-limit', '1048577', [], 'restriction'),
        ('huge', '18446744073709551616', [], 'restriction'),
        ('negative', '-1', [], 'assertion'),
    ]:
        PORT_CASES.append((kind + '-read-' + identity,
            f'(get-{kind}-n {opener} {count})', expected, error))
for textual, open_port, make_buffer, write, length in [
    (True, 'open-string-output-port', '(make-string 524288 #\\a)', 'put-string', 'string-length'),
    (False, 'open-bytevector-output-port', '(make-bytevector 524288 7)', 'put-bytevector', 'bytevector-length'),
]:
    identity = 'string' if textual else 'bytevector'
    unit = '(put-char p #\\x)' if textual else '(put-u8 p 9)'
    PORT_CASES.append((identity + '-output-boundary',
        f'(let-values (((p get) ({open_port}))) (let ((b {make_buffer})) '
        f'({write} p b) ({write} p b) ({length} (get))))', ['1048576'], None))
    PORT_CASES.append((identity + '-output-over-limit',
        f'(let-values (((p get) ({open_port}))) (let ((b {make_buffer})) '
        f'({write} p b) ({write} p b) '
        f'(guard (c ((implementation-restriction-violation? c) ({length} (get)))) '
        f'{unit} (quote accepted))))', ['1048576'], None))
    PORT_CASES.append((identity + '-output-partial-prefix',
        f'(let-values (((p get) ({open_port}))) (let ((b {make_buffer})) '
        f'({write} p b) ({write} p b 0 524287) '
        f'(guard (c ((implementation-restriction-violation? c) ({length} (get)))) '
        f'({write} p b 0 2) (quote accepted))))', ['1048576'], None))

RECORD_CASES = [
    ('record-rtd-immediate', '(record-rtd #f)', [], 'assertion'),
    ('field-vector-immediate',
     "(make-record-type-descriptor 't #f #f #f #f #f)", [], 'assertion'),
    ('parent-constructor-immediate',
     "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) "
     '(make-record-constructor-descriptor t #t #f))', [], 'assertion'),
    ('type-name-check-before-fields',
     '(guard (c (else (let* ((m (condition-message c)) (n (string-length m))) '
     '(string=? "Expected symbol" (substring m (max 0 (- n 15)) n))))) '
     '(make-record-type-descriptor #f #f #f #f #f #f))', ['#t'], None),
    ('protocol-check-before-parent',
     '(guard (c (else (let* ((m (condition-message c)) (n (string-length m))) '
     '(string=? "Expected procedure" (substring m (max 0 (- n 18)) n))))) '
     "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) "
     '(make-record-constructor-descriptor t #t #t)))', ['#t'], None),
]
for name in ['record-accessor', 'record-mutator']:
    RECORD_CASES.append((name + '-immediate-instance',
        "(let ((t (make-record-type-descriptor 't #f #f #f #f '#((mutable x))))) "
        '((' + name + ' t 0) #f' + (' 42' if name == 'record-mutator' else '') + '))',
        [], 'assertion'))
for name in ['record-accessor', 'record-mutator', 'record-field-mutable?']:
    for index, error in [('1', 'assertion'), ('2', 'assertion'),
                         ('1048575', 'assertion'), ('1048576', 'range'),
                         ('-1', 'range'), ('0.0', 'type')]:
        RECORD_CASES.append((name + '-index-' + index,
            "(let ((t (make-record-type-descriptor 't #f #f #f #f '#((mutable x))))) "
            '(' + name + ' t ' + index + '))', [], error))

CONSTRUCTOR_CASES = []
for identity, value in [('false', '#f'), ('true', '#t'), ('number', '0'),
                        ('character', '#\\a'), ('symbol', "'x"), ('nil', "'()"),
                        ('vector', "'#()"), ('string', '"x"'),
                        ('type', "(make-record-type-descriptor 't #f #f #f #f '#())")]:
    CONSTRUCTOR_CASES.append(('constructor-domain-' + identity,
                              '(record-constructor ' + value + ')', [], 'assertion'))
CONSTRUCTOR_CASES.append(('constructor-valid-empty-record',
    "(let* ((t (make-record-type-descriptor 't #f #f #f #f '#())) "
    '(new (record-constructor (make-record-constructor-descriptor t #f #f)))) '
    '(eq? (record-rtd (new)) t))', ['#t'], None))
PROTOCOL_FALSE = ("(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) "
                  '(record-constructor (make-record-constructor-descriptor '
                  't #f (lambda (n) #f))))')
CONSTRUCTOR_CASES.extend([
    ('constructor-protocol-result-payload',
     '(guard (c (else (list (assertion-violation? c) (condition-who c) '
     '(condition-message c) (condition-irritants c)))) ' + PROTOCOL_FALSE + ')',
     ['(#t record-constructor "Protocol did not return a procedure" (#f))'], None),
    ('constructor-protocol-result-uncaught', PROTOCOL_FALSE, [], 'uncaught'),
    ('constructor-protocol-result-identity',
     '(let ((payload (vector 42))) (guard (c (else '
     '(eq? payload (car (condition-irritants c))))) '
     "(let ((t (make-record-type-descriptor 't #f #f #f #f '#()))) "
     '(record-constructor (make-record-constructor-descriptor '
     't #f (lambda (n) payload))))))', ['#t'], None),
])


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--noncontinuable', action='store_true')
    parser.add_argument('--records', action='store_true')
    parser.add_argument('--constructors', action='store_true')
    parser.add_argument('--parents', action='store_true')
    parser.add_argument('--transcoders', action='store_true')
    parser.add_argument('--ports', action='store_true')
    parser.add_argument('--tables', action='store_true')
    args = parser.parse_args()
    if sum([args.noncontinuable, args.records, args.constructors, args.parents, args.transcoders, args.ports, args.tables]) > 1:
        parser.error('专项模式只能选择一种')
    cases = (TABLE_CASES if args.tables else PORT_CASES if args.ports else TRANSCODER_CASES if args.transcoders else PARENT_CASES if args.parents else CONSTRUCTOR_CASES if args.constructors else RECORD_CASES if args.records else
             NONCONTINUABLE_CASES if args.noncontinuable else CASES)
    report_path = (ROOT / args.report).resolve()
    report_path.relative_to(ROOT / 'docs/evidence')
    if report_path.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/condition-boundary-review' / report_path.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-r6rs-return.patch'), work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk',
                                 work / 'java-runtime')
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    records = []
    if build.returncode == 0:
        for identity, body, values, error in cases:
            source = '(import (rnrs)) ' + body
            program = work / (identity + '.ss')
            program.write_text(source + '\n')
            expected = {'output': '', 'values': values, 'error': error, 'exit_status': None}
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
    report = {
        'schema_version': 1,
        'success': len(records) == len(cases) and all(r['passed'] for r in records)
                   and unchanged and frozen,
        'tests': len(records), 'passed': sum(r['passed'] for r in records),
        'cases': records, 'steps': steps, 'execution': context(),
        'source_digests': before, 'source_unchanged': unchanged,
        'frozen_source_unchanged': frozen, 'java_build': java_build,
        'java_reference_patch': reference,
        'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'scope': ('哈希表缺键删除的回调版本、真实写重入拒绝、确定性自定义hash桶枚举、不可变检查消息及顺序、即时值域十三组双VM独立预期；桶次序为冻结兼容政策，不提升为R6RS统一顺序。'
                  if args.tables else
                  '内存端口负位置/越界位置、读取容量及二进制/文本输出固有限额和部分写入十六组双VM独立预期。'
                  if args.ports else
                  'string->bytevector编码结果的1MiB上限：UTF8、UTF16 BOM、CRLF扩展、Latin1、空输入和编码错误优先级九组双VM独立预期；不替代全部转码语义。'
                  if args.transcoders else
                  '条件定义的非条件父类型、sealed及重名字段检查顺序和合法继承五组独立预期；具体message属于冻结兼容政策。'
                  if args.parents else
                  '公开record-constructor九种坏描述符域、零字段合法构造及协议返回非过程的载荷/身份/错误码十三组双VM独立预期；不替代全部记录协议。'
                  if args.constructors else
                  '记录即时值域、20位索引与本地字段范围、多个坏参数检查顺序二十五组双VM独立预期；不替代全部记录协议。'
                  if args.records else
                  '非继续处理器返回零一多值后生成条件的message与irritants三组双VM独立预期。'
                  if args.noncontinuable else
                  '条件工厂错误载荷、即时值参数域、公开及生成过程arity与零多值十五组双VM独立预期；不替代全部条件或记录语义验收。'),
    }
    with report_path.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'passed', 'source_unchanged']},
                     ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
