#!/usr/bin/env python3
"""执行生成的真实 Rust 测试，保存完整失败输出与逐断言状态；未迁移同样阻止完成。"""
import hashlib
import json
from pathlib import Path
import re
import subprocess
from evidence_context import context
from manual_tests import cases as manual_cases

ROOT = Path(__file__).resolve().parents[1]


def main():
    catalog = json.loads((ROOT / 'compat/java-tests.json').read_text())
    manual = manual_cases(catalog)
    command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--test',
               'java_language', '--', '--test-threads=1', '--format=terse']
    run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    failed = set(re.findall(r'^---- (\S+) stdout ----$', run.stdout, re.MULTILINE))
    summary = re.search(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;', run.stdout)
    expected = len(catalog['cases'])
    complete = summary is not None and int(summary[2]) + int(summary[3]) == expected and int(summary[4]) == 0
    cases = []
    for index, case in enumerate(catalog['cases']):
        name = ''.join(c.lower() if c.isalnum() and c.isascii() else '_' for c in case['id'])
        name = f'java_{index:04}_{name}'
        cases.append({'id': case['id'], 'rust_test': name,
                      'status': ('失败' if name in failed else '通过') if complete else '执行不完整'})
    manual_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                      '--test', 'java_runtime', '--', '--test-threads=1', '--format=pretty']
    manual_run = subprocess.run(manual_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status = dict(re.findall(r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', manual_run.stdout, re.MULTILINE))
    unit_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                    '--lib', '--', '--test-threads=1', '--format=pretty']
    unit_run = subprocess.run(unit_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status.update({'unit::' + name: status for name, status in re.findall(
        r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', unit_run.stdout, re.MULTILINE)})
    cli_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust-cli',
                   '--test', 'java_cli', '--', '--test-threads=1', '--format=pretty']
    cli_run = subprocess.run(cli_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status.update({'cli::' + name: status for name, status in re.findall(
        r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', cli_run.stdout, re.MULTILINE)})
    contract_command = ['python3', 'tools/check_rust_contracts.py']
    contract_run = subprocess.run(contract_command, cwd=ROOT, text=True, capture_output=True, timeout=600)
    contract_report = json.loads((ROOT / 'docs/evidence/rust-contracts.json').read_text())
    for case in contract_report['cases']:
        manual_status['contract::' + case['id']] = 'ok' if case['passed'] else 'FAILED'
    probe_command = ['python3', 'tools/run_embedding_probes.py']
    probe_run = subprocess.run(probe_command, cwd=ROOT, text=True, capture_output=True, timeout=600)
    probe_report = json.loads((ROOT / 'docs/evidence/embedding-probes.json').read_text())
    for case in probe_report['cases']:
        manual_status['probe::' + case['id']] = 'ok' if case['passed'] else 'FAILED'
    ids = {a['id'] for method in catalog['methods'] for a in method['assertions']}
    generated_ids = {c['id'] for c in catalog['cases']}
    manual_ids = set()
    for case in manual:
        if case['id'] not in ids or case['id'] in generated_ids or case['id'] in manual_ids:
            raise ValueError('Invalid or duplicate manual migration: ' + case['id'])
        manual_ids.add(case['id'])
        statuses = [manual_status.get(name) for name in case.get('rust_tests', [case['rust_test']])]
        status = 'FAILED' if 'FAILED' in statuses else 'ok' if all(s == 'ok' for s in statuses) else None
        cases.append({**case, 'status': {'ok': '通过', 'FAILED': '失败'}.get(status, '执行不完整')})
    unported = [a['id'] for method in catalog['methods'] for a in method['assertions'] if 'case' not in a and a['id'] not in manual_ids]
    complete = complete and all(c['status'] != '执行不完整' for c in cases)
    report = {'schema_version': 1, 'command': command, 'exit_code': run.returncode,
              'execution': context(),
              'catalog_sha256': hashlib.sha256((ROOT / 'compat/java-tests.json').read_bytes()).hexdigest(),
              'generated_file_sha256': hashlib.sha256((ROOT / 'crates/scheme/tests/java_language.rs').read_bytes()).hexdigest(),
              'execution_complete': complete, 'generated': expected,
              'passed': int(summary[2]) if summary else 0, 'failed': int(summary[3]) if summary else expected,
              'manual_migrated': len(manual), 'manual_command': manual_command,
              'manual_exit_code': manual_run.returncode, 'manual_stdout': manual_run.stdout, 'manual_stderr': manual_run.stderr,
              'unit_command': unit_command, 'unit_exit_code': unit_run.returncode,
              'unit_stdout': unit_run.stdout, 'unit_stderr': unit_run.stderr,
              'cli_command': cli_command, 'cli_exit_code': cli_run.returncode,
              'cli_stdout': cli_run.stdout, 'cli_stderr': cli_run.stderr,
              'contract_command': contract_command, 'contract_exit_code': contract_run.returncode,
              'contract_stdout': contract_run.stdout, 'contract_stderr': contract_run.stderr,
              'probe_command': probe_command, 'probe_exit_code': probe_run.returncode,
              'probe_stdout': probe_run.stdout, 'probe_stderr': probe_run.stderr,
              'manual_file_sha256': hashlib.sha256((ROOT / 'crates/scheme/tests/java_runtime.rs').read_bytes()).hexdigest(),
              'manual_support_sha256': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                                       for path in sorted((ROOT / 'crates/scheme/tests/support').glob('*.rs'))},
              'manual_manifests_sha256': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                                         for path in sorted((ROOT / 'compat').glob('manual*tests.json'))},
              'unported': unported, 'all_java_assertions_passed': complete and run.returncode == 0 and manual_run.returncode == 0 and unit_run.returncode == 0 and cli_run.returncode == 0 and contract_run.returncode == 0 and probe_run.returncode == 0 and not unported,
              'cases': cases, 'stdout': run.stdout, 'stderr': run.stderr}
    (ROOT / 'docs/evidence/java-tests-rust.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print({k: report[k] for k in ['execution_complete', 'generated', 'passed', 'failed', 'all_java_assertions_passed']})
    print('尚需等价移植的 Java 断言:', len(unported))
    return 0 if report['all_java_assertions_passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
