"""在同一份 SDK 上核对通用宿主逐点迁移，并重放全部对应 JUnit 方法。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
from xml.etree import ElementTree as ET

from evidence_context import context
from run_async_signature_review import sources
from run_jvm_review import digests

ROOT = (Path.home() / 'parrot/lang/scheme')
EVIDENCE = ROOT/'docs/evidence'

def read(path):
    return json.loads(path.read_bytes())

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def receipt(name):
    folder=ROOT/'docs/progress/evidence'/name
    record=read(folder/'report.json')
    assert record['passed'] and record['source_sha256']==digest(folder/'raw.json')
    return read(folder/'raw.json')

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', required=True, action='store_true',
                        help='仅汇总旧 host-api 批次；当前宿主验收使用 run_sdk_host_suite.py')
    parser.add_argument('--sdk', required=True)
    parser.add_argument('--batch', required=True)
    parser.add_argument('--part', action='append', required=True)
    parser.add_argument('--mixed', action='append', default=[])
    args=parser.parse_args()
    assert Path.cwd()==ROOT
    assert all(re.fullmatch('[a-z0-9-]+', name) for name in [args.sdk,args.batch,*args.part,*args.mixed])
    sdk_path=EVIDENCE/(args.sdk+'.json')
    sdk=read(sdk_path)
    archive=ROOT/sdk['archive']
    kit=ROOT/'.env'/args.sdk/'parrot-scheme-sdk'
    fixed=sources(kit)
    assert sdk['success'] and sdk['source_unchanged'] and digest(archive)==sdk['archive_sha256']
    assert fixed==sdk['source_digests']==sources(ROOT)
    inventory=receipt('host-module-inventory-20261127-r02')
    scope=receipt('host-execution-deadline-scope-20261127-r01')
    host=ROOT/'.runtime/upstream-jvm/host-api-20261127'
    core=ROOT/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    java_sources=read(EVIDENCE/'jvm-reader-dot-20261127-r01.json')['source_after']
    assert digests(host)==inventory['host_sources']==scope['host_sources'] and digests(core)==java_sources
    expected={r['id']:{p['id'] for p in r['assertions']} for r in inventory['methods']+scope['methods'] if r['scope']=='通用宿主'}
    all_generic=set.union(*expected.values())
    catalog=ROOT/'compat/host-mixed-assertions.json'
    mixed_required={r['id'] for r in read(catalog)['points'] if r['decision'] in ('通用宿主待迁移','通用投影待迁移并保留 UI 观察')}
    assert all_generic.isdisjoint(mixed_required)
    work=ROOT/'.env'/args.batch
    work.mkdir()
    result=dict(success=False,execution=context(),sdk_report=str(sdk_path.relative_to(ROOT)),
                sdk_report_sha256=digest(sdk_path),archive_sha256=digest(archive),
                harness_sha256=digest(Path(__file__)),catalog_sha256=digest(catalog),source_digests=fixed,parts={},steps=[])
    def run(cmd):
        cp=subprocess.run(list(map(str,cmd)),cwd=ROOT,text=True,capture_output=True,timeout=900)
        result['steps'].append(dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr))
        cp.check_returncode()
    generic=set()
    mixed=set()
    try:
        for is_mixed,names in [(False,args.part),(True,args.mixed)]:
            for name in names:
                path=EVIDENCE/(name+'.json')
                data=read(path)
                assert name not in result['parts'] and data['success'] and data['source_unchanged']
                assert all(data['source_digests'].get(k)==v for k,v in fixed.items())
                if 'archive_sha256' in data:
                    assert data['archive_sha256']==result['archive_sha256']
                else:
                    # 每个子批次使用独立 target。Cargo 的实际编译输出必须指向解包后的 crate。
                    assert any(step['command'][0]=='cargo' and str(kit/'crates') in step['stderr']
                               for step in data['steps']), name
                rows=[m['java'] for m in data['mappings']]
                ids={r if isinstance(r,str) else r['id'] for r in rows}
                assert len(ids)==len(rows)
                if is_mixed:
                    assert data['mixed_catalog_sha256']==result['catalog_sha256'] and ids<=mixed_required
                    mixed.update(ids)
                else:
                    assert ids<=all_generic
                    generic.update(ids)
                result['parts'][name]=dict(sha256=digest(path),ids=sorted(ids),mixed=is_mixed)
        assert generic==all_generic, sorted(all_generic-generic)
        classes=work/'classes'
        classes.mkdir()
        old=str(ROOT/'.env/host-module-inventory-20261127-r02/classes')
        javac=next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
        run([str(classes) if a==old else a for a in javac])
        junit=next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
        junit=junit[:junit.index('--select-class')]
        ix=junit.index('--class-path')+1
        paths=junit[ix].split(':')
        assert paths[0]==old
        junit[ix]=':'.join([str(classes),*paths[1:]])
        for method in sorted(expected):
            junit+=['--select-method','parrot.lang.scheme.platform.'+method]
        run([*junit,'--reports-dir',work/'xml','--disable-ansi-colors','--details','summary'])
        cases=[c for f in (work/'xml').glob('TEST-*.xml') for c in ET.parse(f).getroot().findall('testcase')]
        executed={c.get('classname').split('.')[-1]+'#'+c.get('name').removesuffix('()') for c in cases}
        assert len(cases)==len(executed)==len(expected) and executed==expected.keys()
        assert all(all(c.find(tag) is None for tag in ('skipped','failure','error')) for c in cases)
        assert sources(kit)==sources(ROOT)==fixed and digest(archive)==sdk['archive_sha256']
        assert all(digest(EVIDENCE/(n+'.json'))==r['sha256'] for n,r in result['parts'].items())
        assert digests(host)==inventory['host_sources'] and digests(core)==java_sources and digest(catalog)==result['catalog_sha256']
        result.update(success=True,source_unchanged=True,tests=len(executed),generic_methods=sorted(executed),generic_points=sorted(generic),
                      mixed_points=sorted(mixed),mixed_remaining=sorted(mixed_required-mixed),
                      scope=f'同一源码 SDK 对照 {len(executed)} 个通用宿主方法、{len(generic)} 个原登记点。混合登记点另有 {len(mixed)}/{len(mixed_required)} 个通过。')
    finally:
        with (EVIDENCE/(args.batch+'.json')).open('x') as stream:
            json.dump(result,stream,ensure_ascii=False,indent=2)
    print(result['scope'])

if __name__=='__main__':
    main()
