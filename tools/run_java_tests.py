#!/usr/bin/env python3
"""执行生成的真实 Rust 测试，保存完整失败输出与逐断言状态；未迁移同样阻止完成。"""
import hashlib
import argparse
import json
from pathlib import Path
import re
import subprocess
from evidence_context import context
from manual_tests import cases as manual_cases
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]

def generated_cases(catalog, declarations, updates):
    removed = {name for change in updates for name in change.get('removed_methods', [])}
    methods = {name: method for change in updates for method, name in change.get('rust_methods', {}).items()
               if isinstance(name, str)}
    actual = {int(name.split('_', 2)[1]): name for name in declarations}
    if not (len(actual) == len(declarations) == len(catalog) and set(actual) == set(range(len(catalog)))):
        raise ValueError('生成的测试序号不完整或重复')
    cases, retired = [], {}
    for index, case in enumerate(catalog):
        point = case['id']
        slug = ''.join(c.lower() if c.isalnum() and c.isascii() else '_' for c in point)
        name = actual[index]
        if name != f'java_{index:04}_{slug}':
            previous, ordinal = point.rsplit('/', 1)
            if previous not in removed or name not in methods:
                raise ValueError('测试名称变化缺少 JVM 迁移登记：' + point)
            new_id = methods[name] + '/' + ordinal
            new_slug = ''.join(c.lower() if c.isalnum() and c.isascii() else '_' for c in new_id)
            if name != f'java_{index:04}_{new_slug}':
                raise ValueError('新方法的断言序号与测试名称不匹配：' + name)
            retired[point] = new_id
            point = new_id
        cases.append((point,name))
    return cases,retired


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('所有测试只允许在指定远端运行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, help='写入 docs/evidence 下的新批次，保留原报告')
    parser.add_argument('--historical-reference', action='store_true', help='重跑旧六阶段迁移清单')
    parser.add_argument('--workspace-report', type=Path, help='复用同一源码的完整 std 工作区运行报告')
    args = parser.parse_args()
    output = ROOT / 'docs/evidence/java-tests-rust.json'
    if args.report:
        output = (ROOT / args.report).resolve()
        output.relative_to(ROOT / 'docs/evidence')
        if output.exists():
            parser.error('报告已存在，请使用新批次')
    if not args.historical_reference:
        from current_java_migration import execute
        if not args.report:
            from datetime import datetime, timezone
            output = output.with_name('java-current-' + datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ') + '.json')
        workspace = None
        if args.workspace_report:
            workspace = args.workspace_report.resolve(strict=True)
            workspace.relative_to(ROOT / 'docs/evidence')
        return execute(output, workspace)
    if args.workspace_report:
        parser.error('旧六阶段清单单独执行所有测试')
    before = source_digests()
    catalog = json.loads((ROOT / 'compat/java-tests.json').read_text())
    generated = ROOT / 'crates/scheme/tests/java_language.rs'
    declarations = re.findall(r'^fn (java_\d+_\w+)\(', generated.read_text(), re.M)
    delta_files = [ROOT/'compat'/name for name in ('jvm-language-update-20261204.json','jvm-port-range-20261204.json')]
    planned, retired = generated_cases(catalog['cases'], declarations, [json.loads(path.read_bytes()) for path in delta_files])
    manual = manual_cases(catalog)
    command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--test',
               'java_language', '--', '--test-threads=8', '--format=pretty']
    print('阶段 1/6：自动语言断言', flush=True)
    run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    observations = re.findall(r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', run.stdout, re.MULTILINE)
    observed = dict(observations)
    summary = re.search(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;', run.stdout)
    expected = len(catalog['cases'])
    complete = (summary is not None and int(summary[2]) + int(summary[3]) == expected and int(summary[4]) == 0
                and len(observations) == len(observed) == expected)
    print('自动语言：' + (summary[0] if summary else '执行不完整'), flush=True)
    cases = []
    for point, name in planned:
        cases.append({'id': point, 'rust_test': name,
                      'status': {'ok': '通过', 'FAILED': '失败'}.get(observed.get(name), '执行不完整')})
    manual_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                      '--test', 'java_runtime', '--', '--test-threads=1', '--format=pretty']
    print('阶段 2/6：人工迁移运行时场景', flush=True)
    manual_run = subprocess.run(manual_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status = dict(re.findall(r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', manual_run.stdout, re.MULTILINE))
    unit_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                    '--lib', '--', '--test-threads=1', '--format=pretty']
    print('阶段 3/6：单元与独立模型', flush=True)
    unit_run = subprocess.run(unit_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status.update({'unit::' + name: status for name, status in re.findall(
        r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', unit_run.stdout, re.MULTILINE)})
    cli_command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust-cli',
                   '--test', 'java_cli', '--', '--test-threads=1', '--format=pretty']
    print('阶段 4/6：独立 CLI 进程', flush=True)
    cli_run = subprocess.run(cli_command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    manual_status.update({'cli::' + name: status for name, status in re.findall(
        r'^test (\S+) \.\.\. (ok|FAILED|ignored)$', cli_run.stdout, re.MULTILINE)})
    contract_command = ['python3', 'tools/check_rust_contracts.py']
    print('阶段 5/6：Rust 静态合同', flush=True)
    contract_run = subprocess.run(contract_command, cwd=ROOT, text=True, capture_output=True, timeout=600)
    if contract_run.returncode == 0:
        contract_report = json.loads((ROOT / 'docs/evidence/rust-contracts.json').read_text())
        for case in contract_report['cases']:
            manual_status['contract::' + case['id']] = 'ok' if case['passed'] else 'FAILED'
    probe_command = ['python3', 'tools/run_embedding_probes.py']
    print('阶段 6/6：嵌入探针', flush=True)
    probe_run = subprocess.run(probe_command, cwd=ROOT, text=True, capture_output=True, timeout=600)
    if probe_run.returncode == 0:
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
    unchanged = before == source_digests()
    report = {'schema_version': 1, 'command': command, 'exit_code': run.returncode,
              'retired_generated_ids': retired,
              'generated_deltas': {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in delta_files},
              'scope': '六阶段冻结目录与已登记的生成用例替换。完整当前 JVM 方法及断言总表另由 SDK 覆盖审查裁定。',
              'source_digests': before, 'source_unchanged': unchanged,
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
              'unported': unported, 'all_java_assertions_passed': unchanged and complete and run.returncode == 0 and manual_run.returncode == 0 and unit_run.returncode == 0 and cli_run.returncode == 0 and contract_run.returncode == 0 and probe_run.returncode == 0 and not unported,
              'cases': cases, 'stdout': run.stdout, 'stderr': run.stderr}
    with output.open('x' if args.report else 'w', encoding='utf-8') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print({k: report[k] for k in ['execution_complete', 'generated', 'passed', 'failed', 'all_java_assertions_passed']})
    print('尚需等价移植的 Java 断言:', len(unported))
    return 0 if report['all_java_assertions_passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
