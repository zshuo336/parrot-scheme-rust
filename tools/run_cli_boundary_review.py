#!/usr/bin/env python3
"""仅在指定远端对照真实JVM/Rust CLI的转义名称与参数边界。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from evidence_context import context
from jvm_cli_artifacts import current_cli_identity
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def frames(messages):
    result = bytearray()
    for message in messages:
        body = json.dumps(message, ensure_ascii=False).encode()
        result.extend(f'Content-Length: {len(body)}\r\n\r\n'.encode() + body)
    return bytes(result)


def decode_frames(data):
    result = []
    while data:
        header, data = data.split(b'\r\n\r\n', 1)
        length = int(header.split(b':', 1)[1])
        result.append(json.loads(data[:length]))
        data = data[length:]
    return result


def message(method, params=None, identifier=None):
    value = {'jsonrpc': '2.0', 'method': method}
    if params is not None:
        value['params'] = params
    if identifier is not None:
        value['id'] = identifier
    return value


def lsp_case(source, offset, name, local):
    uri = 'file:///boundary.ss'
    messages = [message('initialize', {}, 1),
                message('textDocument/didOpen', {'textDocument': {
                    'uri': uri, 'version': 1, 'text': source}}),
                message('textDocument/hover', {'textDocument': {'uri': uri},
                    'position': {'line': 0, 'character': offset}}, 2),
                message('shutdown', identifier=3), message('exit')]
    return {'input': frames(messages), 'expected_name': name, 'local': local}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    directory = ROOT / '.env/cli-boundary-review' / target.stem
    directory.mkdir(parents=True, exist_ok=False)
    sources = source_digests()
    reference = current_cli_identity(ROOT)
    jar = ROOT / reference['java_jar']
    built = subprocess.run(['cargo', 'build', '--offline', '--locked', '--release',
                            '-p', 'parrot-scheme-rust-cli'], cwd=ROOT, capture_output=True,
                           text=True, timeout=600)
    commands = {'java': ['java', '-jar', str(jar)],
                'rust': [str(ROOT / '.env/target/release/parrot-scheme-rust')]}
    cases = []

    def observe(command, data):
        try:
            process = subprocess.run(command, cwd=directory, input=data,
                                     capture_output=True, timeout=30)
            return {'exit_code': process.returncode,
                    'stdout': process.stdout.decode('utf-8'),
                    'stderr': process.stderr.decode('utf-8')}
        except subprocess.TimeoutExpired:
            return {'exit_code': 124, 'stdout': '', 'stderr': 'timeout'}

    if built.returncode == 0:
        planned = [('plain-builtin', 'map', 1, 'map', False),
                   ('escaped-builtin', r'\x6d;ap', 2, 'map', False),
                   ('internal-escape-builtin', r'm\x61;p', 2, 'map', False),
                   ('whole-escape-builtin', r'\x6d;\x61;\x70;', 2, 'map', False),
                   ('plain-local', '(define a 1) a', 13, 'a', True),
                   ('escaped-local', r'(define \x61; 1) \x61;', 18, 'a', True),
                   ('escaped-unicode-local', r'(define \x4e2d; 1) \x4e2d;', 20, '\u4e2d', True)]
        for name, source, offset, symbol, local in planned:
            spec = lsp_case(source, offset, symbol, local)
            observed = {}
            for implementation, command in commands.items():
                result = observe(command + ['--lsp'], spec['input'])
                try:
                    result['messages'] = decode_frames(result['stdout'].encode())
                    response = next(m for m in result['messages'] if m.get('id') == 2)
                    hover = response.get('result')
                    contents = hover.get('contents', {}).get('value', '') if isinstance(hover, dict) else ''
                    expected = f'`{symbol}`\n\nlocal lexical binding' if local else f'`{symbol}`\n\n'
                    result['passed'] = (result['exit_code'] == 0 and not result['stderr'] and
                                        (contents == expected if local else contents.startswith(expected)))
                except (ValueError, StopIteration, KeyError):
                    result['passed'] = False
                observed[implementation] = result
            cases.append({'name': name, 'source': source, 'position': offset,
                          'expected_name': symbol, 'local': local, 'observed': observed,
                          'passed': all(result['passed'] for result in observed.values())})
        for name in ['ok.ss', '-source.ss', '--source.ss']:
            (directory / name).write_text('42\n')
        (directory / 'library.sls').write_text('(library (boundary) (export) (import (rnrs)))\n')
        programs = [
            ('help', ['--help'], '', 0, 'help'),
            ('no-prompt-then-repl', ['--no-prompt', '--repl'], '42\n:quit\n', 0, '42'),
            ('repl-then-no-prompt', ['--repl', '--no-prompt'], '42\n:quit\n', 0, '42'),
            ('single-hyphen-file', ['-source.ss'], '', 0, '42'),
            ('literal-double-hyphen-file', ['--', '--source.ss'], '', 0, '42'),
            ('arguments-after-file', ['ok.ss', '--help'], '', 0, '42'),
            ('library-count-257', ['--library', 'library.sls'] * 257 + ['ok.ss'], '', 2, 'error'),
            ('format-checks-missing-library', ['--library', 'missing.sls', '--format', 'ok.ss'], '', 1, 'error'),
            ('format-checks-duplicate-library', ['--library', 'library.sls', '--library', 'library.sls', '--format', 'ok.ss'], '', 1, 'error'),
        ]
        (directory / 'empty.ss').write_text('')
        quota_arguments = []
        for index in range(16):
            name = f'quota-{index}.sls'
            (directory / name).write_text(';' + ' ' * 1_048_574 + '\n')
            quota_arguments.extend(['--library', name])
        programs.extend([
            ('format-total-source-exact', quota_arguments + ['--format', 'empty.ss'], '', 0, 'empty'),
            ('format-total-source-over', quota_arguments + ['--format', 'ok.ss'], '', 1, 'error'),
        ])
        for name, arguments, data, code, expectation in programs:
            observed = {}
            for implementation, command in commands.items():
                result = observe(command + arguments, data.encode())
                valid = (bool(result['stderr']) if expectation == 'error' else
                         '\u7528\u6cd5' in result['stdout'] and not result['stderr'] if expectation == 'help' else
                         not result['stdout'] and not result['stderr'] if expectation == 'empty' else
                         result['stdout'] == '42\n' and not result['stderr'])
                result['passed'] = result['exit_code'] == code and valid
                observed[implementation] = result
            cases.append({'name': name, 'arguments': arguments, 'expected_exit': code,
                          'expected_output': expectation, 'observed': observed,
                          'passed': all(result['passed'] for result in observed.values())})
        for name, space in [('space', ' '), ('tab', '\t'), ('nbsp', '\u00a0'),
                            ('ogham', '\u1680'), ('figure', '\u2007'),
                            ('narrow-nbsp', '\u202f'), ('ideographic', '\u3000')]:
            for ending, newline in [('lf', '\n'), ('cr', '\r'), ('crlf', '\r\n'),
                                    ('nel', '\u0085'), ('crnel', '\r\u0085'),
                                    ('ls', '\u2028')]:
                source = (f'(list #\\a{space}#| (comment{newline}'
                          f'         untouched{newline}|#{newline}1){newline}')
                if name in {'nbsp', 'figure', 'narrow-nbsp'}:
                    expected = (f'(list #\\a{space}#| (comment{newline}'
                                f'    untouched{newline}    |#{newline}    1){newline}')
                else:
                    expected = (f'(list #\\a{space}#| (comment{newline}'
                                f'         untouched{newline}|#{newline}  1){newline}')
                path = directory / f'format-{name}-{ending}.ss'
                path.write_text(source)
                observed = {}
                for implementation, command in commands.items():
                    result = observe(command + ['--format', str(path)], b'')
                    result['passed'] = (result['exit_code'] == 0 and not result['stderr']
                                        and result['stdout'] == expected)
                    observed[implementation] = result
                cases.append({'name': f'format-{name}-{ending}', 'source': source,
                              'expected_output': expected, 'observed': observed,
                              'passed': all(result['passed'] for result in observed.values())})
    unchanged = sources == source_digests()
    frozen_unchanged = reference == current_cli_identity(ROOT)
    report = {'schema_version': 1, 'execution': context(), 'source_digests': sources,
              'source_unchanged': unchanged, 'frozen_source_unchanged': frozen_unchanged,
              **reference,
              'rust_binary_sha256': sha(Path(commands['rust'][0])) if built.returncode == 0 else None,
              'build': {'exit_code': built.returncode, 'stdout': built.stdout, 'stderr': built.stderr},
              'tests': 60, 'executed': len(cases), 'passed': sum(c['passed'] for c in cases),
              'cases': cases, 'success': built.returncode == 0 and len(cases) == 60 and
                  all(c['passed'] for c in cases) and unchanged and frozen_unchanged,
              'scope': '真实双CLI进程的七组Reader解码名称hover、十一组共有参数/总源码额度边界及七种空白乘六种行尾的42组格式化扫描；每组有独立预期，不覆盖全部CLI或语言符合性。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    for case in cases:
        print(json.dumps({'name': case['name'], 'passed': case['passed'],
                          'implementations': {key: value['passed'] for key, value in case['observed'].items()}}), flush=True)
    print('报告:', target, flush=True)
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
