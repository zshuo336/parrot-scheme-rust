"""在指定远端重放原始元数据 JUnit、双 VM 文档和只读反例。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = (Path.home() / 'parrot/lang/scheme')
sys.path.insert(0, str(ROOT/'tools'))
from evidence_context import context
from host_sdk_consumer import configure_consumer, resolved_manifests
from run_jvm_review import digests
from run_update_regression import source_digests


def read(path):
    return json.loads(path.read_bytes())


def source_id(project, fixtures):
    result = source_digests(project)
    for name in ('HostMetadataProbe.java', 'HostMetadataProbe.rs', 'run_host_metadata_review.py'):
        result['tools/'+name] = hashlib.sha256((fixtures/name).read_bytes()).hexdigest()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--batch', required=True)
    parser.add_argument('--candidate', type=Path, default=ROOT)
    args = parser.parse_args()
    project = args.candidate.resolve()
    fixtures = project/'tools' if (project/'tools/HostMetadataProbe.java').is_file() else ROOT/'tools'
    if (Path.cwd()!=ROOT or not re.fullmatch('[a-z0-9-]+', args.batch)
            or (project!=ROOT and not project.is_relative_to(ROOT/'.env'))):
        parser.error('需要指定远端及其独立候选目录')
    work = ROOT/'.env'/args.batch
    work.mkdir()
    report = ROOT/'docs/evidence'/(args.batch+'.json')
    if report.exists(): parser.error('批次已存在')
    env = dict(os.environ, CARGO_TARGET_DIR=str(work/'target'))
    recorded = ROOT/'docs/progress/evidence/host-module-inventory-20261127-r02'
    baseline = read(recorded/'raw.json')
    assert hashlib.sha256((recorded/'raw.json').read_bytes()).hexdigest()==read(recorded/'report.json')['source_sha256']
    host = ROOT/'.runtime/upstream-jvm/host-api-20261127'
    assert baseline['success'] and digests(host)==baseline['host_sources']
    frozen = ROOT/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    reference = read(ROOT/'docs/evidence/jvm-reader-dot-20261127-r01.json')
    assert digests(frozen)==reference['source_after']
    before = source_id(project, fixtures)
    out = dict(success=False, source_digests=before, execution=context(), steps=[], mappings=[])

    def run(cmd, cwd=project, *, rejected=False):
        cp = subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,capture_output=True,text=True,timeout=900)
        out['steps'].append(dict(command=cp.args, exit_code=cp.returncode, stdout=cp.stdout, stderr=cp.stderr))
        if rejected:
            assert cp.returncode!=0 and 'error[E0596]' in cp.stderr and 'cannot borrow' in cp.stderr
        else:
            cp.check_returncode()
        return cp.stdout

    try:
        methods=[r for r in baseline['methods'] if r['id'].startswith('HostMetadataTest#')]
        assert len(methods)==1 and len(methods[0]['assertions'])==11
        java_classes=work/'classes'
        java_classes.mkdir()
        old_classes=ROOT/'.env/host-module-inventory-20261127-r02/classes'
        args_compile=next(s['command'] for s in baseline['steps'] if s['command'][0]=='javac')
        run([str(java_classes) if arg==str(old_classes) else arg for arg in args_compile]+[fixtures/'HostMetadataProbe.java'])
        launcher=next(s['command'] for s in baseline['steps'] if '--select-class' in s['command'])
        launcher=launcher[:launcher.index('--select-class')]
        index=launcher.index('--class-path')+1
        parts=launcher[index].split(':')
        assert parts[0]==str(old_classes)
        launcher[index]=':'.join([str(java_classes),*parts[1:]])
        run([*launcher,'--select-class','parrot.lang.scheme.platform.HostMetadataTest','--reports-dir',work/'xml'])
        cases=[c for path in (work/'xml').glob('TEST-*.xml') for c in ET.parse(path).getroot().findall('testcase')]
        assert len(cases)==1 and cases[0].get('name')==methods[0]['id'].split('#')[1]+'()'
        assert not any(cases[0].find(tag) is not None for tag in ('failure','error','skipped'))
        oracle=json.loads(run(['java','-cp',launcher[index],'HostMetadataProbe']))
        assert len(oracle['exports'])==9 and oracle['version']==['0',str(2**63-1)]
        consumer=work/'consumer'
        (consumer/'src').mkdir(parents=True)
        (consumer/'Cargo.toml').write_text(
            '[workspace]\n[package]\nname="metadata-probe"\nversion="0.0.0"\nedition="2024"\n'
            '[features]\nstd=["parrot-scheme-rust/std","parrot-scheme-host-metadata/std"]\n'
            '[dependencies]\n'+''.join(
                f'{name}={{path={json.dumps(str(project/"crates"/directory))},default-features=false}}\n'
                for name,directory in [('parrot-scheme-rust','scheme'),('parrot-scheme-host-metadata','host-metadata')]))
        shutil.copy2(fixtures/'HostMetadataProbe.rs',consumer/'src/main.rs')
        shutil.copy2(project/'Cargo.lock',consumer/'Cargo.lock')
        expected = configure_consumer(project, consumer)
        expected['parrot-scheme-host-metadata'] = project/'crates/host-metadata/Cargo.toml'
        # 以项目锁文件为起点，仅新增独立 consumer 包。其后全部运行强制锁定。
        run(['cargo','check','--offline'],consumer)
        metadata = json.loads(run(['cargo','metadata','--offline','--locked','--format-version','1'],consumer))
        out['resolved_manifests'] = resolved_manifests(metadata, expected)
        for flags in ([],['--features','std']):
            actual=json.loads(run(['cargo','run','--offline','--locked','--quiet',*flags],consumer))
            assert actual==oracle
        out['document']=oracle

        lib=project/'crates/host-metadata/src/lib.rs'
        source=lib.read_text().splitlines()
        rust_test='metadata_reflects_registration_without_invoking_or_disclosing_host_bodies'
        checks=['calls.load(','value["library"]','value["version"]','entry["name"]','entry["capability"]',
                'entry["minimumArguments"]','entry["maximumWaitNanos"]','entry["results"]']
        for flags in ([],['--no-default-features']):
            result=run(['cargo','test','--offline','--locked','-p','parrot-scheme-host-metadata',*flags,'--lib'])
            assert f'tests::{rust_test} ... ok' in result and '3 passed; 0 failed' in result
        for j,marker in enumerate(checks):
            line=next(i for i,s in enumerate(source,1) if marker in s and s.strip().startswith(('assert_eq!','entry[')))
            out['mappings'].append(dict(java=methods[0]['assertions'][j],rust=rust_test,line=line))
        for index,(name,operation) in enumerate([
            ('clear_document','doc.as_json().as_object_mut()'),
            ('clear_exports','doc.as_json()["exports"].as_array_mut()'),
            ('clear_entry','doc.as_json()["exports"][0].as_object_mut()'),
        ],8):
            line=next(i for i,s in enumerate(source,1) if 'fn '+name+'(' in s)
            (consumer/'src/main.rs').write_text('use parrot_scheme_host_metadata::HostMetadata;\n'
                'fn main() {}\nfn '+name+'(doc: &HostMetadata) { '+operation+'.unwrap().clear(); }\n')
            run(['cargo','check','--offline','--locked'],consumer,rejected=True)
            out['mappings'].append(dict(java=methods[0]['assertions'][index],rust=name,line=line,error='E0596'))
        out['source_unchanged']=source_id(project,fixtures)==before and digests(host)==baseline['host_sources'] and digests(frozen)==reference['source_after']
        out.update(success=out['source_unchanged'] and len(out['mappings'])==11, tests=11,
                   scope='原 HostMetadataTest 运行成功。11 个原断言映射，其中三项只读性直接核对 E0596。两个独立 Rust 消费者配置的九个导出与真实 JVM 文档结构逐值一致。')
    finally:
        with report.open('x') as stream: json.dump(out,stream,ensure_ascii=True,indent=2)
    print(dict(success=out['success'],mappings=len(out['mappings']),steps=len(out['steps'])))
    return 0 if out['success'] else 1


if __name__=='__main__':
    raise SystemExit(main())
