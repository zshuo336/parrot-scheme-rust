"""把冻结 JVM 函数签名的四个原方法绑定到正式 Rust 源码及实际执行记录。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

from evidence_context import context
from run_async_signature_review import sources

ROOT = Path(__file__).resolve().parents[1]
MAPPING = {
    'effectfulEntriesRequireNonMainOwnersAndCapabilitiesAreBoundedNames': 'effectful_entries_and_capability_names',
    'unicodeAndCollectionSchemasBoundActualElementsAndRejectWrongTypes': 'unicode_and_collection_schemas_bound_actual_elements',
    'immutableSignaturesAcceptOptionalSuffixesAndExactMultipleValueCounts': 'immutable_signatures_optional_suffixes_and_result_counts',
    'invalidSignatureBudgetsAndWaitsFailAtRegistration': 'invalid_signature_budgets_and_waits',
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--batch', required=True)
    parser.add_argument('--candidate', type=Path, default=ROOT)
    args = parser.parse_args()
    project = args.candidate.resolve(strict=True)
    if project != ROOT and not project.is_relative_to(ROOT/'.env'):
        parser.error('候选必须位于远端隔离环境')
    if ROOT != (Path.home() / 'parrot/lang/scheme') or not args.batch.replace('-', '').isalnum():
        parser.error('仅限指定远端、独立批次')
    dest = ROOT / 'docs/evidence' / (args.batch + '.json')
    if dest.exists():
        parser.error('报告已存在')
    host = ROOT / 'docs/progress/evidence/host-module-inventory-20261127-r02'
    reference = (host / 'raw.json').read_bytes()
    digest = hashlib.sha256(reference).hexdigest()
    receipt = json.loads((host / 'report.json').read_bytes())
    if not receipt['passed'] or digest != receipt['source_sha256']:
        raise ValueError('宿主原始 JUnit 证据失效')
    inventory = json.loads(reference)
    rows = [row for row in inventory['methods'] if row['id'].startswith('HostFunctionSpecTest#')]
    assert len(rows) == len(MAPPING) and all(row['id'] in inventory['executed'] for row in rows)
    before = sources(project)
    out = dict(success=False, execution=context(), source_digests=before, steps=[], mappings=[],
               inventory_sha256=digest, scope='宿主签名四个原方法。每种配置运行五项 Rust 行为测试和五项编译期反例，另含两个 Clippy 配置和格式检查。')
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / '.env' / args.batch / 'target'))

    def run(argv):
        result = subprocess.run(argv, capture_output=True, text=True, cwd=project, env=env, timeout=2400)
        out['steps'].append(dict(command=argv, exit_code=result.returncode, stdout=result.stdout, stderr=result.stderr))
        result.check_returncode()
        return result.stdout

    try:
        run(['cargo', 'fmt', '--all', '--check'])
        for flags in ([], ['--no-default-features']):
            base = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', *flags]
            runtime = run([*base, '--lib', 'host_contract::tests'])
            docs = run([*base, '--doc', 'host_contract'])
            for name in [*MAPPING.values(), 'scheme_calls_validate_before_admission_and_after_callback']:
                if not re.search(r'^test host_contract::tests::' + name + r' \.\.\. ok$', runtime, re.M):
                    raise ValueError(name)
            if len(re.findall(r'^test .*host_contract\.rs .*compile fail \.\.\. ok$', docs, re.M)) != 5:
                raise ValueError('五个预期的 Rust 编译失败反例未全部运行')
            run(['cargo', 'clippy', '--offline', '--locked', '-p', 'parrot-scheme-rust', *flags,
                 '--all-targets', '--no-deps', '--', '-D', 'warnings'])
        for row in rows:
            name = MAPPING[row['id'].split('#')[1]]
            for a in row['assertions']:
                out['mappings'].append(dict(java=a['id'], line=a['line'], rust=name, scope='运行时或 Rust 类型合同'))
        out['tests'] = 20
        out['source_unchanged'] = sources(project) == before
        out['success'] = len(out['mappings']) == 30 and out['source_unchanged']
    finally:
        with dest.open('x') as stream:
            json.dump(out, stream, ensure_ascii=True, indent=2)
        print(dict(success=out['success'], steps=len(out['steps']), mappings=len(out['mappings'])), flush=True)
    return 0 if out['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
