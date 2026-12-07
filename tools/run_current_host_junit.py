"""从当前未修改的工程归档构建宿主测试，逐名复跑通用及混合方法。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from xml.etree import ElementTree as ET

from audit_current_jvm_sources import require, sha
from audit_current_jvm_migration import unique
from audit_reference_sdk_migration import sdk_test, suite_passes
from evidence_context import context
from run_jvm_review import digests
from run_sdk_host_matrix import receipt

ROOT=Path(__file__).resolve().parents[1]


def additional_host_points(methods, baseline, contract, device_scope):
    current = unique(methods, 'id')
    missing = baseline - current.keys()
    require(not missing, '历史宿主方法已移除，需重新裁定：' + ', '.join(sorted(missing)))
    registered = unique([p for p in contract['points'] if p['java_file'].startswith('host-api/')], 'id')
    by_method = {}
    for point_id, point in registered.items():
        by_method.setdefault(point_id.rsplit('/', 1)[0], {})[point_id] = point
    additions = {}
    for name in sorted(current.keys() - baseline):
        method = current[name]
        if name in device_scope['methods']:
            source_hash = hashlib.sha256(method['source'].encode('utf-8')).hexdigest()
            require(method['file'] == device_scope['java_file']
                    and source_hash == device_scope['methods'][name]['sha256'],
                    '设备扩展测试有变化，需复核范围：' + name)
            continue
        require(name in by_method, '新增宿主方法未登记：' + name)
        assertions = unique(method['assertions'], 'id')
        points = by_method[name]
        require(assertions and assertions.keys() == points.keys(), '宿主断言清单已变化：' + name)
        for key, point in points.items():
            assertion = assertions[key]
            require((method['file'], assertion['source'], assertion['operation']) ==
                    (point['java_file'], point['java_expression'], point['operation']),
                    '宿主断言内容已变化：' + key)
        additions[name] = {key: 'java_executor::' + point['rust_test'] for key, point in points.items()}
    return additions


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    for key in ('junit','host-matrix','report'):
        parser.add_argument('--'+key,required=True,type=Path)
    parser.add_argument('--sdk',type=Path,help='旧矩阵仅含摘要时指定对应 SDK 原始报告')
    parser.add_argument('--extra-generic-method',action='append',default=[],help='本版新增且已判定为通用宿主合同的 JUnit 方法，可重复指定')
    args=parser.parse_args()
    if Path.cwd()!=ROOT or ROOT!=(Path.home() / 'parrot/lang/scheme'):
        parser.error('只允许在指定远端运行')
    for path in (args.junit,args.host_matrix,args.report):
        path.resolve().relative_to(ROOT/'docs/evidence')
    original=json.loads(args.junit.read_bytes())
    matrix=json.loads(args.host_matrix.read_bytes())
    src=ROOT/'.env/jvm-review'/args.junit.stem/'sources'
    scope=ROOT/'compat/host-mixed-assertions.json'
    require(original['success'] and original['source_unchanged'] and digests(src)==original['source_after'],
            '当前原版与执行来源不符')
    require(matrix['success'] and matrix['source_unchanged'] and not matrix['mixed_remaining']
            and matrix['catalog_sha256']==sha(scope), '宿主范围或混合清单不符')
    generic=set(matrix['generic_methods'])
    included_points={row['id'] for row in json.loads(scope.read_bytes())['points']
                     if row['decision'] in ('通用宿主待迁移','通用投影待迁移并保留 UI 观察')}
    require(included_points==set(matrix['mixed_points']), '混合登记点不符')
    mixed={point.rsplit('/',1)[0] for point in included_points}
    work=ROOT/'.env'/args.report.stem
    classes=work/'classes'
    classes.mkdir(parents=True)
    junit=ROOT/'.env/downloads/junit-platform-console-standalone-1.8.2.jar'
    deps=[ROOT/name for name in json.loads((ROOT/'compat/java-baseline.json').read_bytes())['dependencies']]
    cp=os.pathsep.join(map(str,[junit,*deps,ROOT/'.env/downloads/gson-2.10.1.jar']))
    result=dict(success=False,execution=context(),mixed_methods=sorted(mixed),
                steps=[],sources={str(p.resolve().relative_to(ROOT)):sha(p) for p in (scope,args.junit,args.host_matrix,Path(__file__))})

    def run(command, output=None):
        cp=subprocess.run(list(map(str,command)),capture_output=True,text=True,timeout=600)
        if output is not None:
            output.write_text(cp.stdout)
        result['steps'].append(dict(command=cp.args,exit_code=cp.returncode,
                                    stdout=str(output) if output is not None else cp.stdout,stderr=cp.stderr))
        cp.check_returncode()

    try:
        inventory = receipt('host-module-inventory-20261127-r02')
        catalog = work / 'host-catalog.json'
        catalog_tool = ROOT / 'tools/JavaTestCatalog.java'
        contract = ROOT / 'compat/jvm-executor-pause-20261201.json'
        device_contract = ROOT / 'compat/host-ui-method-additions.json'
        run(['java', catalog_tool, src, 'host-api'], output=catalog)
        baseline = set(unique(inventory['methods'], 'id'))
        methods = json.loads(catalog.read_bytes())['methods']
        device_scope = json.loads(device_contract.read_bytes())
        additions = additional_host_points(methods, baseline, json.loads(contract.read_bytes()), device_scope)
        require(set(args.extra_generic_method) <= generic | additions.keys(),
                '指定方法不在已审查的通用宿主范围内')
        if additions:
            # 旧矩阵只记录 SDK 报告摘要，可用 --sdk 补齐该报告的位置。
            sdk_path = args.sdk or ROOT / matrix['sdk_report']
            sdk_path.resolve().relative_to(ROOT / 'docs/evidence')
            sdk = json.loads(sdk_path.read_bytes())
            require(sha(sdk_path) == matrix['sdk_report_sha256'] and sdk['success']
                    and sdk['source_unchanged'] and sdk['source_digests'] == matrix['source_digests']
                    and sdk['archive_sha256'] == matrix['archive_sha256'], '宿主矩阵与 SDK 来源不符')
            passed = suite_passes(sdk, 'full-std')
            for mapping in additions.values():
                for target in set(mapping.values()):
                    sdk_test(target, passed)
            result['sdk_report_sha256'] = sha(sdk_path)
        generic.update(additions)
        expected = generic | mixed
        result.update(generic_methods=sorted(generic), additional_host_points=additions,
                      host_inventory_methods=len(baseline), current_host_methods=len(methods),
                      reviewed_device_additions=sorted(m['id'] for m in methods if m['id'] in device_scope['methods']),
                      device_contract_sha256=sha(device_contract),
                      host_catalog_sha256=sha(catalog), host_catalog_tool_sha256=sha(catalog_tool),
                      additional_contract_sha256=sha(contract))
        sources=[p for sub in ('core/src/main/java','host-api/src/main/java','host-api/src/test/java')
                 for p in sorted((src/sub).rglob('*.java'))]
        run(['javac','--release','11','-encoding','UTF-8','-cp',cp,'-d',classes,*sources])
        selectors=[v for name in sorted(expected) for v in ('--select-method','parrot.lang.scheme.platform.'+name)]
        run(['java','-Xmx768m','-jar',junit,'--class-path',os.pathsep.join((str(classes),str(src/'core/src/main/resources'),cp)),
             *selectors,'--reports-dir',work/'xml','--disable-ansi-colors','--details','summary'])
        rows=[case for f in (work/'xml').glob('TEST-*.xml') for case in ET.parse(f).getroot().findall('testcase')]
        executed=[case.get('classname').rsplit('.',1)[-1]+'#'+case.get('name').removesuffix('()') for case in rows]
        complete=len(rows)==len(expected) and set(executed)==expected and all(
            all(case.find(t) is None for t in ('skipped','failure','error')) for case in rows)
        if 'working_snapshot' in original:
            result['working_snapshot']=original['working_snapshot']
        else:
            result['commit']=original['upstream_archive']['commit']
        result.update(tests=len(rows),executed=sorted(executed),source_unchanged=digests(src)==original['source_after'],
                      extra_generic_methods=sorted(additions),scope='通用宿主及有通用迁移登记点的混合方法逐名执行，混合方法按完整 Java 测试运行。')
        result['success']=complete and result['source_unchanged']
    finally:
        with args.report.open('x') as stream:
            json.dump(result,stream,ensure_ascii=False,indent=2)
    print({k:result[k] for k in ('success','tests','source_unchanged')})
    return 0 if result['success'] else 1


if __name__=='__main__':
    raise SystemExit(main())
