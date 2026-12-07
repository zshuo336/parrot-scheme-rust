#!/usr/bin/env python3
"""在远端以真实CLI进程对照首次输入和reset后的SIGINT及编译取消。"""
import argparse
import hashlib
import json
from pathlib import Path
import signal
import subprocess
import time

from evidence_context import context
from jvm_cli_artifacts import current_cli_identity
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
MACRO = ('(import (rnrs)) (define-syntax stall (lambda (stx) '
         '(display "EXPANDING") (newline) (flush-output-port (current-output-port)) '
         '(let loop () (loop)))) (stall)\n')


def observe(command, directory, reset, expansion):
    output = directory / 'stdout.txt'
    errors = directory / 'stderr.txt'
    events = []
    with output.open('wb') as out, errors.open('wb') as err:
        process = subprocess.Popen(command, cwd=directory, stdin=subprocess.PIPE,
                                   stdout=out, stderr=err)

        def wait_for(predicate, seconds=15):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                if predicate():
                    return True
                if process.poll() is not None:
                    return False
                time.sleep(0.01)
            return False

        def send(text):
            try:
                process.stdin.write(text.encode())
                process.stdin.flush()
                return True
            except (BrokenPipeError, OSError):
                return False

        try:
            ready = wait_for(lambda: 'scheme> ' in output.read_text())
            events.append({'stage': 'initial-prompt', 'passed': ready})
            if ready and reset:
                send('41\n:reset\n')
                ready = wait_for(lambda: '41\n' in output.read_text()
                                 and '会话已重置' in output.read_text())
                events.append({'stage': 'reset-complete', 'passed': ready})
            if ready and expansion:
                send(':budget 1000000000\n' + MACRO)
                ready = wait_for(lambda: 'EXPANDING\n' in output.read_text())
                events.append({'stage': 'macro-entered', 'passed': ready})
            if ready:
                process.send_signal(signal.SIGINT)
                if expansion:
                    cancelled = wait_for(lambda: '[cancelled]' in errors.read_text())
                    events.append({'stage': 'expansion-cancelled', 'passed': cancelled})
                else:
                    # 等到处理器有机会消费信号，再验证同一进程的输入恢复。
                    time.sleep(0.1)
                sent = send('(+ 20 22)\n:quit\n')
                recovered = sent and wait_for(lambda: '42\n' in output.read_text())
                events.append({'stage': 'same-process-recovery', 'passed': recovered})
            try:
                process.stdin.close()
            except BrokenPipeError:
                pass
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
                events.append({'stage': 'process-terminated-before-deadline', 'passed': False})
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
    return {'command': command, 'events': events, 'exit_code': process.returncode,
            'stdout': output.read_text(), 'stderr': errors.read_text(),
            'passed': all(event['passed'] for event in events) and process.returncode == 0}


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
    directory = ROOT / '.env/repl-interrupt-review' / target.stem
    directory.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = current_cli_identity(ROOT)
    subprocess.run(['cargo', 'build', '--offline', '--locked', '--release', '-p',
                    'parrot-scheme-rust-cli', '--bin', 'parrot-scheme-rust'], cwd=ROOT, check=True)
    rust = ROOT / '.env/target/release/parrot-scheme-rust'
    binary_sha = hashlib.sha256(rust.read_bytes()).hexdigest()
    commands = {
        'java': ['java', '-jar', str(ROOT / reference['java_jar']), '--repl'],
        'rust': [str(rust), '--repl'],
    }
    cases = []
    for reset in [False, True]:
        for expansion in [False, True]:
            name = ('reset' if reset else 'first') + ('-expansion' if expansion else '-idle')
            observed = {}
            for language, command in commands.items():
                case_dir = directory / (name + '-' + language)
                case_dir.mkdir()
                observed[language] = observe(command, case_dir, reset, expansion)
            case = {'name': name, 'observed': observed,
                    'passed': all(value['passed'] for value in observed.values())}
            cases.append(case)
            print(json.dumps({'name': name, 'passed': case['passed'],
                              'implementations': {key: value['passed']
                                                  for key, value in observed.items()}}), flush=True)
    unchanged = before == source_digests()
    stable = reference == current_cli_identity(ROOT) and binary_sha == hashlib.sha256(rust.read_bytes()).hexdigest()
    report = {'schema_version': 1, 'success': all(case['passed'] for case in cases) and unchanged and stable,
              'tests': len(cases), 'passed': sum(case['passed'] for case in cases),
              'cases': cases, 'source_digests': before, 'source_unchanged': unchanged,
              'execution': context(), **reference, 'rust_binary_sha256': binary_sha,
              'artifacts_unchanged': stable,
              'scope': '首次提示符及reset后空闲SIGINT、首次及reset后宏展开SIGINT的四组真实双CLI进程取消与恢复；不覆盖全部终端或平台。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
