#!/usr/bin/env python3
"""冻结JDK增量解码oracle与实际JVM/Rust捕获接口的回归，只在指定远端执行。"""
import argparse
import json
from pathlib import Path
import subprocess

from compat import digest
from jvm_cli_artifacts import current_cli_identity, probe_classpath
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧报告')
    before = source_digests()
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    output = ROOT / '.env/utf8-capture-review'
    output.mkdir(parents=True, exist_ok=True)
    fixture = ROOT / 'crates/scheme/tests/fixtures/host-utf8.tsv'
    sources = [ROOT / 'tools/HostUtf8Oracle.java', ROOT / 'tools/HostUtf8CaptureProbe.java']
    commands = [
        ['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath, '-d', str(output), *map(str, sources)],
        ['java', '-cp', str(output) + ':' + classpath, 'HostUtf8Oracle'],
        ['java', '-cp', str(output) + ':' + classpath, 'HostUtf8CaptureProbe'],
        ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--lib', 'utf8_capture::tests', '--', '--test-threads=1'],
        ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--test', 'java_runtime', 'utf8', '--', '--test-threads=1'],
    ]
    steps = []
    for command in commands:
        try:
            run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=180)
            steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            steps.append({'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                          'stderr': text(failure.stderr), 'timed_out': True})
        if steps[-1]['exit_code']:
            break
    required = ['java_host_io::binary_utf8_capture_replaces_malformed_sequences_like_jdk',
                'java_compilation_inspector::malformed_binary_transformer_output_uses_utf8_replacement']
    success = (len(steps) == len(commands) and all(step['exit_code'] == 0 for step in steps)
               and steps[1]['stdout'].encode() == fixture.read_bytes()
               and steps[2]['stdout'].splitlines() == ['PASS\truntime-utf8', 'PASS\tinspector-utf8']
               and '1 passed; 0 failed' in steps[3]['stdout']
               and all(f'test {name} ... ok' in steps[4]['stdout'] for name in required)
               and before == source_digests() and reference == current_cli_identity(ROOT))
    report = {'schema_version': 1, 'success': success, 'tests': 3, 'oracle_buckets': 262,
              'oracle_samples': 303872, 'steps': steps, 'source_unchanged': before == source_digests() and reference == current_cli_identity(ROOT),
              'source_digests': before, 'oracle_sha256': digest(fixture),
              'probe_sha256': {str(p.relative_to(ROOT)): digest(p) for p in sources},
              'jvm_reference': reference, 'execution': context(),
              'scope': '冻结JDK逐字节UTF8前缀与终结303872样本、262摘要桶的一项独立oracle测试，另两项真实宿主及检查器捕获测试；不改变R6RS转码器消费规则，不代替完整迁移。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': report['tests'], 'oracle_samples': report['oracle_samples']}))
    for step in steps:
        if step['exit_code']:
            print(step['stdout'][-5000:] + step['stderr'][-5000:])
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
