"""按当前上游原版的 AST 核对语言迁移，保留旧基线和同源码 SDK 的执行证据。"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

from evidence_context import context
from manual_tests import cases as manual_cases
from run_update_regression import source_digests


ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def unique(rows, key):
    indexed = {row[key]: row for row in rows}
    if len(indexed) != len(rows):
        raise ValueError('登记标识重复：' + key)
    return indexed


def require(ok, message):
    if not ok:
        raise ValueError(message)


def baseline_targets(catalog, migration, sdk_passed):
    """从原清单重建一对多映射，并核对 SDK、编译合同与包外探针的实际输出。"""
    targets = {}
    for index, case in enumerate(catalog['cases']):
        suffix = ''.join(c.lower() if c.isascii() and c.isalnum() else '_' for c in case['id'])
        targets[case['id']] = [f'java_{index:04}_{suffix}']
    for case in manual_cases(catalog):
        targets[case['id']] = case.get('rust_tests', [case['rust_test']])
    contracts = Counter(re.findall(r'^(\w+): 通过$', migration['contract_stdout'], re.M))
    probes = Counter(name for name, count, total in re.findall(
        r'^(\w+): (\d+)/(\d+)$', migration['probe_stdout'], re.M) if int(count) > 0 and count == total)
    require(migration['contract_exit_code'] == migration['probe_exit_code'] == 0, '宿主检查进程失败')
    for case in migration['cases']:
        key = case['id']
        names = case.get('rust_tests', [case['rust_test']])
        require(targets.get(key) == names and case['rust_test'] in names, key + ' 登记点映射与移植清单不符')
        for name in names:
            if name.startswith('contract::'):
                executed = contracts[name.removeprefix('contract::')]
            elif name.startswith('probe::'):
                executed = probes[name.removeprefix('probe::')]
            else:
                executed = sdk_passed[name.removeprefix('unit::').removeprefix('cli::')]
            require(executed == 1, key + ' 缺少唯一通过记录：' + name)
    return targets


def audit(junit_path, migration_path, sdk_path, report):
    junit, migration, sdk = map(read, (junit_path, migration_path, sdk_path))
    mapping_path = ROOT/'compat/jvm-current-migration.json'
    baseline_path = ROOT/'compat/java-tests.json'
    mapping = read(mapping_path)
    require(junit['success'] and junit['source_unchanged'] and
            junit['upstream_archive']['commit'] == mapping['commit'], '上游原版执行或提交不匹配')
    catalog_path = ROOT/'.env/jvm-review'/junit_path.stem/'source-test-catalog.json'
    require(sha(catalog_path) == junit['catalog_sha256'], '原版测试目录摘要不符')
    methods = unique(read(catalog_path)['methods'], 'id')
    catalog = read(baseline_path)
    original = unique(catalog['methods'], 'id')
    require(sorted(methods) == junit['declared_methods'] == junit['executed_methods'], '源码与执行方法不符')
    require(methods.keys() == original.keys() | mapping['methods'].keys()
            and not original.keys() & mapping['methods'].keys(), '方法范围已变化')
    require(migration['execution_complete'] and migration['all_java_assertions_passed']
            and migration['source_unchanged'] and not migration['unported']
            and migration['catalog_sha256'] == sha(baseline_path), '基线迁移证据不完整')
    require(sdk['success'] and sdk['source_unchanged'] and
            sdk['source_digests'] == migration['source_digests'] == source_digests() and
            sha(ROOT/sdk['archive']) == sdk['archive_sha256'], '迁移、源码与 SDK 候选不一致')
    baseline_cases = unique(migration['cases'], 'id')
    expected_base = {a['id'] for method in original.values() for a in method['assertions']}
    require(expected_base == baseline_cases.keys(), '基线逐断言清单不符')
    suite, = [s for s in sdk['steps'] if 'test' in s['command'] and '--workspace' in s['command']]
    require(suite['exit_code'] == 0, 'SDK workspace 测试执行失败')
    passed = Counter(re.findall(r'^test (.+?) \.\.\. ok$', suite['stdout'], re.M))
    require(sum(passed.values()) == sdk['test_counts']['full-std'], 'SDK 用例日志与实际执行总数不符')
    targets = baseline_targets(catalog, migration, passed)
    checked = []
    for name, method in methods.items():
        assertions = method['assertions']
        if name in original:
            prior = original[name]
            require(prior['source'] == method['source'] and prior['file'] == method['file'],
                    name + ' 既有方法变更，需要重新审查')
            signature = lambda rows: [(a['id'], a['operation'], a['source']) for a in rows]
            require(signature(prior['assertions']) == signature(assertions), name + ' 既有断言变更')
        else:
            added = mapping['methods'][name]
            require(hashlib.sha256(method['source'].encode()).hexdigest() == added['source_sha256']
                    and len(added['points']) == len(assertions), name + ' 新增方法与映射版本不一致')
        for index, assertion in enumerate(assertions):
            key = assertion['id']
            if name in original:
                case = baseline_cases[key]
                require(case['status'] == '通过' and case['rust_test'], key + ' 基线断言未通过')
                tests = targets[key]
            else:
                require(key == f'{name}/{index + 1}', key + ' 顺序变化')
                tests = added['points'][index]
                require(tests and all(passed[t] == 1 for t in tests), key + ' 缺少唯一通过记录')
            checked.append(dict(id=key, file=method['file'], line=assertion['line'],
                                operation=assertion['operation'], rust_tests=tests,
                                evidence='migration' if name in original else 'sdk'))
    unique(checked, 'id')
    report.update(success=True, tests=len(checked), methods=len(methods), original_points=len(baseline_cases),
                  added_methods=len(mapping['methods']), added_points=len(checked)-len(baseline_cases),
                  commit=mapping['commit'], archive_sha256=sdk['archive_sha256'], assertions=checked,
                  sources={str(p.relative_to(ROOT)):sha(p) for p in
                           (Path(__file__), ROOT/'tools/manual_tests.py', *sorted((ROOT/'compat').glob('manual*tests.json')),
                            mapping_path, baseline_path, catalog_path, junit_path, migration_path, sdk_path)},
                  scope=f"core 与 cli 原版 {len(methods)} 个 JUnit 方法全部通过。{len(checked)} 个 AST 登记点逐项关联同版 Rust 实测，通用 host-api 与端侧平台分别验收。")


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史提交 b6aed90 的证据。当前入口为 tools/run_java_tests.py')
    for name in ('junit', 'migration', 'sdk', 'report'):
        parser.add_argument('--'+name, required=True, type=Path)
    args = parser.parse_args()
    for p in (args.junit, args.migration, args.sdk, args.report):
        p.resolve().relative_to(ROOT/'docs/evidence')
    result = dict(success=False, execution=context())
    with args.report.open('x') as output:
        try:
            audit(args.junit.resolve(), args.migration.resolve(), args.sdk.resolve(), result)
        except (ValueError, KeyError, OSError) as exc:
            result['error'] = str(exc)
        json.dump(result, output, ensure_ascii=False, indent=2)
    print({k: v for k, v in result.items() if k in ('success','methods','tests','added_points','error')})
    return 0 if result['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
