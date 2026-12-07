#!/usr/bin/env python3
"""远端比较冻结JVM的字符串续行、井号分隔和UTF16 token边界。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def cases():
    result = []
    for index, ending in enumerate(['\n', '\r', '\r\n', '\x85', '\r\x85', '\u2028']):
        result.append((f'continuation-keeps-next-line-{index}',
                       '(map char->integer (string->list "a\\' + ending + '\nb"))',
                       '(97 98)\n' if ending == '\r' else '(97 10 98)\n', None))
    for name, character in [('vtab', '\x0b'), ('formfeed', '\x0c'), ('paragraph', '\u2029')]:
        result.append((f'continuation-rejects-{name}', '"a\\' + character + '\nb"', '', 'reader'))
        result.append((f'continuation-preserves-raw-{name}',
                       '(map char->integer (string->list "a\\\n' + character + 'b"))',
                       f'(97 {ord(character)} 98)\n', None))
    for name, expression, expected in [
        ('boolean-adjacency', '(list #t#f)', '(#t #f)\n'),
        ('numeric-adjacency', '(list #e1#i2)', '(1 2.0)\n'),
        ('radix-adjacency', '(list #e#x10#i2)', '(16 2.0)\n'),
        ('datum-comment-adjacency', '(list #t#;ignored#f)', '(#t #f)\n'),
        ('continuation-intraline-control', '(map char->integer (string->list "a\\\t \u00a0\n\t \u00a0b"))', '(97 98)\n'),
        ('ordinary-spaced-control', '(list #t #f #e1 #i2)', '(#t #f 1 2.0)\n'),
    ]:
        result.append((name, expression, expected, None))
    for name, char, count, error in [('bmp-short', '\u4e2d', 32769, None),
                                     ('bmp-limit', '\u4e2d', 65536, None),
                                     ('bmp-over', '\u4e2d', 65537, 'restriction'),
                                     ('supplementary-short', '\U0001f600', 20000, None),
                                     ('supplementary-limit', '\U0001f600', 32768, None),
                                     ('supplementary-over', '\U0001f600', 32769, 'restriction')]:
        result.append((name, "(string-length (symbol->string '" + char * count + '))',
                       '' if error else str(count) + '\n', error))
    for name, token, expected, error in [
        ('character-plus-hex', '#\\x+41', '', 'reader'),
        ('character-plus-zero', '#\\x+0', '', 'reader'),
        ('character-long-valid', '#\\x' + '0' * 65520 + '41', '65\n', None),
        ('character-long-hex-over', '#\\x' + '0' * 65540 + '41', '', 'restriction'),
        ('character-long-name-over', '#\\' + 'a' * 65540, '', 'restriction'),
    ]:
        result.append((name, f'(char->integer {token})', expected, error))
    for name, count, error in [('escaped-symbol-valid', 65530, None),
                               ('escaped-symbol-over', 65535, 'restriction')]:
        expression = "(string-length (symbol->string '" + 'a' * count + '\\x41;))'
        result.append((name, expression, '' if error else str(count + 1) + '\n', error))
    for name, character, count, error in [
        ('escaped-unicode-bmp-within', '\uff11', 22000, 'reader'),
        ('escaped-unicode-supp-within', '\U0001d7ce', 22000, 'reader'),
        ('escaped-unicode-supp-over', '\U0001d7ce', 33000, 'reader'),
    ]:
        result.append((name, "'a\\x" + character * count + ';', '', error))
    for name, depth, nesting, error in [('block-comment-at-limit', 0, 128, None),
                                       ('block-comment-in-list', 1, 128, None),
                                       ('block-comment-deepdatum', 20, 128, None),
                                       ('block-comment-over', 0, 129, 'restriction'),
                                       ('block-comment-deepdatum-over', 20, 129, 'restriction')]:
        expression = '(begin ' * depth + '#|' * nesting + ' ignored ' + '|#' * nesting + '42' + ')' * depth
        result.append((name, expression, '' if error else '42\n', error))
    for index, token in enumerate(['1_0', '#xA_B', '1/2_0', '1/2|3', '1|0/2',
                                    '+inf.0|3', '+nan.0|0', '1_0+2i', '1/2|3+2i',
                                    '#x1_0', '1/2|1048576', '1a|1048576',
                                    '1e|1048576', '1|1048576|1', '1/2|3@0',
                                    '2@1/2|3', '#x+INF.0|3']):
        result.append((f'numeric-reject-{index}', token, '', 'reader'))
        result.append((f'numeric-string-reject-{index}',
                       '(string->number ' + scheme_string(token) + ')', '#f\n', None))
    for index, token, expected in [
        (0, '1|0', '0.0\n'), (1, '1/2', '1/2\n'),
        (2, '#xA', '10\n'), (3, '1e2|2', '96.0\n'),
        (4, '#e1.25|2', '1\n'), (5, '+inf.0', '+inf.0\n'),
    ]:
        result.append((f'numeric-control-{index}', token, expected, None))
    for name, token in [('width', '1|1048576'), ('exponent', '#e1e19001')]:
        result.append(('numeric-restriction-' + name, token, '', 'restriction'))
    for name, expression, expected, error in [
        ('numeric-string-limit', '(string->number (string-append (make-string 65535 #\\0) "1"))', '1\n', None),
        ('numeric-string-over', '(string->number (string-append (make-string 65536 #\\0) "1"))', '', 'restriction'),
        ('numeric-string-noncandidate-over', '(string->number (make-string 65537 #\\a))', '#f\n', None),
    ]:
        result.append((name, expression, expected, error))
    for index, token in enumerate(['1@#x1', '1@#e1', '1@#i2', '1@#d+inf.0']):
        result.append((f'numeric-component-prefix-{index}',
                       '(string->number ' + scheme_string(token) + ')', '#f\n', None))
    return result


def scheme_string(text):
    return '"' + ''.join('\\' + char if char in '\\"' else
                         f'\\x{ord(char):x};' if ord(char) < 32 or ord(char) in [133, 8232, 8233]
                         else char for char in text) + '"'


def port_cases():
    result = []
    for name, expression, expected, error in cases():
        for custom in [False, True]:
            literal = scheme_string(expression)
            port = f'(open-string-input-port {literal})'
            if custom:
                port = (f'(let ((text {literal}) (at 0)) '
                        '(make-custom-textual-input-port "one-scalar" '
                        '(lambda (buffer start count) '
                        '(if (or (= count 0) (= at (string-length text))) 0 '
                        '(begin (string-set! buffer start (string-ref text at)) '
                        '(set! at (+ at 1)) 1))) #f #f #f))')
            program = (f'(let ((p {port})) '
                       '(guard (c ((lexical-violation? c) '
                       '(if (and (i/o-read-error? c) (eq? p (i/o-error-port c))) \'reader \'wrong-port)) '
                       '((implementation-restriction-violation? c) \'restriction) (else \'other)) '
                       '(eval (get-datum p) (environment \'(rnrs)))))')
            result.append((name + ('-callback' if custom else '-port'), program,
                           error + '\n' if error else expected, None))
    for name, character in [('fullwidth-letter', '\uff21'), ('arabic-digit', '\u0661'),
                            ('supplementary-digit', '\U0001d7ce')]:
        text = scheme_string('\\x' + character + ';Z')
        port = (f'(let ((text {text}) (at 0)) '
                '(make-custom-textual-input-port "escape-progress" '
                '(lambda (buffer start count) (if (= at (string-length text)) 0 '
                '(begin (string-set! buffer start (string-ref text at)) '
                '(set! at (+ at 1)) 1))) #f #f #f))')
        program = (f'(let ((p {port})) (let ((kind '
                   '(guard (c ((lexical-violation? c) '
                   '(if (and (i/o-read-error? c) (eq? p (i/o-error-port c))) \'reader \'wrong-port)) '
                   '(else \'other)) (get-datum p) \'accepted))) '
                   '(let ((next (lookahead-char p))) '
                   '(list kind (if (eof-object? next) \'eof (char->integer next))))))')
        result.append(('escaped-progress-' + name, program, '(reader 59)\n', None))
    for name, text, expected in [
        ('invalid-hex-at-limit', 'a' * 65534 + '\\xG', 'restriction'),
        ('invalid-x-at-limit', 'a' * 65535 + '\\y', 'reader'),
        ('eof-after-over-x', 'a' * 65535 + '\\x', 'reader'),
        ('semicolon-after-over-x', 'a' * 65535 + '\\x;', 'restriction'),
        ('hex-after-over-x', 'a' * 65535 + '\\x0', 'restriction'),
        ('backslash-over-limit', 'a' * 65536 + '\\x', 'restriction'),
    ]:
        literal = scheme_string(text)
        program = (f'(let* ((text {literal}) (at 0) '
                   '(p (make-custom-textual-input-port "escape-order" '
                   '(lambda (buffer start count) (if (= at (string-length text)) 0 '
                   '(begin (string-set! buffer start (string-ref text at)) '
                   '(set! at (+ at 1)) 1))) #f #f #f))) '
                   '(guard (c ((lexical-violation? c) '
                   '(if (and (i/o-read-error? c) (eq? p (i/o-error-port c))) \'reader \'wrong-port)) '
                   '((implementation-restriction-violation? c) \'restriction) (else \'other)) '
                   '(get-datum p) \'accepted))')
        result.append(('escaped-order-' + name, program, expected + '\n', None))
    return result


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--case-prefix', default='', help='只执行该前缀的场景，报告保留筛选范围')
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    before = source_digests()
    output = ROOT / '.env/reader-lexical-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    reference = current_cli_identity(ROOT)
    steps = []

    def run(command):
        try:
            process = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': process.returncode, 'stdout': process.stdout, 'stderr': process.stderr}
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                    'stderr': text(failure.stderr), 'timed_out': True}
        steps.append(step)
        return step

    compilation = [
        run(['cargo', 'build', '--offline', '--locked', '--release', '--bin', 'parrot-scheme-rust',
             '--manifest-path', str(ROOT / 'Cargo.toml')]),
    ]
    results = []
    planned = cases() + port_cases()
    planned = [case for case in planned if case[0].startswith(args.case_prefix)]
    if not planned:
        raise SystemExit('没有匹配的场景')
    if all(step['exit_code'] == 0 for step in compilation):
        implementations = {'java': ['java', '-jar', str(ROOT / reference['java_jar'])],
                           'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
        for name, expression, expected, error in planned:
            source = '(import (rnrs) (rnrs eval) (rnrs mutable-strings)) ' + expression
            path = output / (name + '.ss')
            path.write_text(source)
            actual = {language: run([*command, str(path)]) for language, command in implementations.items()}
            passed = all(step['exit_code'] == (1 if error else 0)
                         and step['stdout'] == expected
                         and (f'[{error}]' in step['stderr'] if error else not step['stderr'])
                         for step in actual.values())
            results.append({'id': name, 'source': source, 'source_sha256': hashlib.sha256(source.encode()).hexdigest(),
                            'expected_stdout': expected, 'expected_error': error, 'actual': actual, 'passed': passed})
            print(f'{name}: {passed}', flush=True)
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = len(results) == len(planned) and all(case['passed'] for case in results) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(results), 'planned_tests': len(planned),
              'passed': sum(case['passed'] for case in results), 'cases': results, 'steps': steps,
              'source_unchanged': unchanged, 'source_digests': before, 'execution': context(),
              **reference,
              'case_prefix': args.case_prefix,
              'scope': f'词法源码、普通端口及逐字符回调端口双VM对照，场景前缀{args.case_prefix!r}，本次计划{len(planned)}组；包括词法错误的端口身份，不替代完整词法及规范验收。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': len(results), 'passed': report['passed']}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
