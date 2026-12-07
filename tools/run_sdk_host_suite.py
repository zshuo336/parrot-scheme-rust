"""验收当前 JVM 与 Rust SDK 的嵌入接口，或显式重放旧 host-api 模块。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

from run_async_signature_review import sources
from host_sdk_consumer import check_consumer_receipt


ROOT = (Path.home() / 'parrot/lang/scheme')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sdk', required=True)
    parser.add_argument('--batch', required=True)
    parser.add_argument('--historical-reference', action='store_true', help='复现旧 host-api 的逐点迁移矩阵')
    args = parser.parse_args()
    if Path.cwd() != ROOT or not all(re.fullmatch('[a-z0-9-]+', key) for key in (args.sdk, args.batch)):
        parser.error('需要在指定远端运行，SDK 和批次使用项目内标识')
    evidence = ROOT / 'docs/evidence'
    sdk_report = evidence / (args.sdk + '.json')
    if not args.historical_reference:
        subprocess.run(['python3', 'tools/run_sdk_embedding_examples.py', '--host-contracts',
                        '--sdk', str(sdk_report), '--report', str(evidence / (args.batch + '.json'))],
                       check=True)
        return
    sdk = json.loads(sdk_report.read_bytes())
    kit = ROOT / '.env' / args.sdk / 'parrot-scheme-sdk'
    if not (sdk['success'] and sdk['source_unchanged'] and sources(kit) == sdk['source_digests'] == sources(ROOT)
            and hashlib.sha256((ROOT / sdk['archive']).read_bytes()).hexdigest() == sdk['archive_sha256']):
        parser.error('SDK 归档与当前源码不匹配')
    # 汇总器会再次核对子报告的源码、编译路径、归档和逐点映射。
    jobs = []
    for suite in ('registry_executor', 'command_authority', 'nullable_host_result', 'host_deadlines', 'trusted_session'):
        jobs.append((suite, 'run_registry_executor_review', ['--candidate', kit, '--suite', suite], suite == 'trusted_session'))
    for suite in ('host_lifecycle', 'host_registry', 'async_signature', 'host_consumer', 'host_metadata', 'host_signature'):
        jobs.append((suite, 'run_' + suite + '_review', ['--candidate', kit], False))
    for suite in ('managed', 'mixed-deadlines', 'mixed-execution', 'mixed-cancellation'):
        fixture = ROOT / 'compat/host-registry-consumer' / (suite.replace('-', '_') + '.rs')
        jobs.append((suite, 'run_managed_consumer_review', ['--sdk', sdk_report, '--fixture', fixture, '--suite', suite], suite != 'managed'))
    summary = ['python3', 'tools/run_sdk_host_matrix.py', '--historical-reference',
               '--sdk', args.sdk, '--batch', args.batch]
    for suite, driver, flags, mixed in jobs:
        name = args.batch + '-' + suite.replace('_', '-')
        report = evidence / (name + '.json')
        if not report.exists():
            print(name, flush=True)
            subprocess.run(['python3', 'tools/' + driver + '.py', '--historical-reference',
                            '--batch', name, *flags], check=True)
        part = json.loads(report.read_bytes())
        if not part['success'] or not part['source_unchanged']:
            raise SystemExit('已有失败报告，请保留原件并用新批次重试：' + name)
        if driver in ('run_host_consumer_review', 'run_host_metadata_review', 'run_managed_consumer_review'):
            if 'resolved_manifests' in part or '.cargo/scheme-dependencies.toml' in sdk['source_digests']:
                package = ROOT / '.env' / name / 'parrot-scheme-sdk' if driver == 'run_managed_consumer_review' else kit
                check_consumer_receipt(part, package, driver == 'run_host_metadata_review')
        summary.extend(['--mixed' if mixed else '--part', name])
    subprocess.run(summary, check=True)
    result = json.loads((evidence / (args.batch + '.json')).read_bytes())
    if result['mixed_remaining']:
        raise SystemExit('仍有混合宿主登记点缺少证据')


if __name__ == '__main__':
    main()
