"""用空 Cargo 缓存解包、构建并重放新 SDK 中的公开注册表示例。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

root=(Path.home() / 'parrot/lang/scheme')
assert Path.cwd()==root
sys.path.insert(0,str(root/'tools'))
from evidence_context import context
from progress_evidence import differential_passed
from run_candidate_full import compare, suites
from run_release_install_review import license_materials
from run_update_regression import source_digests
from shared_examples import verify as verify_examples
from sdk_language_manual import verify as verify_manual
def read(p):return json.loads(p.read_bytes())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--license', required=True, help='已登记的语言依赖许可批次')
parser.add_argument('--regression', required=True, help='含 std 和 no_std 完整日志的正式批次')
parser.add_argument('--batch', required=True)
parser.add_argument('--jvm-reference', help='当前快照的 JUnit 制品批次，默认使用冻结批次名加 -reference')
parser.add_argument('--source-receipt', help='已完成双配置与共享差分核对的来源批次')
parser.add_argument('--differential-batch', help='共享差分单独重跑时填写其批次名')
parser.add_argument('--published-cli', type=Path, help='用于复建字节比较的候选 CLI')
args = parser.parse_args()
if not all(re.fullmatch('[a-z0-9-]+', value) for value in vars(args).values() if isinstance(value, str)):
    parser.error('需要项目内批次名')
if args.differential_batch and not args.source_receipt:
    parser.error('指定差分批次时需要对应的来源凭据')
batch = args.batch
work=root/'.env'/batch
e=root/'docs/evidence'
before=source_digests()
regression_dir=root/'docs/progress/evidence'/args.regression
regression=read(regression_dir/'raw.json')
receipt=read(regression_dir/'report.json')
assert receipt['passed'] and receipt['source_sha256']==sha(regression_dir/'raw.json')
assert before==regression['source_digests'] and regression['success']
report_dir=root/'docs/progress/evidence'/args.license
raw=report_dir/'raw.json'
assert read(report_dir/'report.json')['passed'] and read(report_dir/'report.json')['source_sha256']==sha(raw)
material,license_info=license_materials(raw,before)
out=dict(success=False,execution=context(),source_digests=before,steps=[],license_sha256=sha(raw),
         regression_sha256=receipt['source_sha256'],test_counts={},test_targets={},
         harness_sha256=sha(Path(__file__)))
if args.source_receipt:
    source_path = e / (args.source_receipt + '-source.json')
    differential_path = e / ((args.differential_batch or args.source_receipt) + '-differential.json')
    source = read(source_path)
    differential = read(differential_path)
    if (not source['success'] or source['source_digests'] != before
            or source['full_sha256'] != receipt['source_sha256']
            or source['counts'] != regression['counts'] or not differential_passed(differential)
            or source['differential_sha256'] != sha(differential_path)
            or differential['source_digests'] != before or source['shared_programs'] != differential['total']):
        parser.error('来源凭据与当前 SDK 的源码、正式回归或共享程序不符')
    out['source_receipt'] = dict(path=str(source_path.relative_to(root)), sha256=sha(source_path),
                                 differential=str(differential_path.relative_to(root)),
                                 differential_sha256=source['differential_sha256'],
                                 shared_programs=source['shared_programs'])
def run(command,cwd=root,env=None,*,combined=False):
    cp=subprocess.run(list(map(str,command)),cwd=cwd,env=env,stdout=subprocess.PIPE,
                      stderr=subprocess.STDOUT if combined else subprocess.PIPE,text=True,timeout=1800)
    step=dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr or '')
    if combined:
        step['combined_output'] = True
    out['steps'].append(step)
    cp.check_returncode()
    return cp.stdout
work.mkdir()
try:
    first=work/'first.tar.gz'
    second=work/'second.tar.gz'
    for archive in (first,second):
        run(['bash','tools/build_source_sdk.sh',raw,archive])
    assert sha(first)==sha(second)
    run(['tar','-xzf',first,'-C',work])
    kit=work/'parrot-scheme-sdk'
    assert source_digests(kit)==before
    assert all(sha(kit/'licenses'/Path(k).relative_to(material.relative_to(root)))==v for k,v in license_info['artifacts'].items())
    rebuild=work/'rebuild'
    entry=kit/'rebuild.py'
    assert sha(entry)==sha(root/'tools/rebuild_sdk.py')
    command=[sys.executable,'-B',entry,rebuild]
    if args.published_cli:
        command.extend(['--published-cli',args.published_cli.resolve(strict=True)])
    run(command,kit)
    rebuilt=read(rebuild/'rebuild.json')
    assert rebuilt['success'] and rebuilt['inputs_sha256']==sha(kit/'inputs.sha256.json')
    if args.published_cli:
        assert rebuilt['byte_identical'] and rebuilt['cli_sha256']==rebuilt['published_cli_sha256']==sha(args.published_cli)
    cache=rebuild/'cargo-home'
    cli=rebuild/'target/release/parrot-scheme-rust'
    assert rebuilt['cli_sha256']==sha(cli)
    assert {s['name'] for s in rebuilt['steps']}=={'rustc','cargo','build','full-std','full-nostd','tail-sum'}
    for s in rebuilt['steps']:
        assert s['exit_code']==0 and s['log']==s['name']+'.log' and sha(rebuild/s['log'])==s['log_sha256']
        out['steps'].append(dict(command=s['command'],exit_code=0,stdout=(rebuild/s['log']).read_text(),stderr='',combined_output=True))
    out['offline_rebuild']=rebuilt
    env=dict(os.environ,CARGO_HOME=str(cache),CARGO_TARGET_DIR=str(rebuild/'target'))
    assert run([cli,'-e','(+ 40 2)'],kit,env)=='42\n'
    out['shared_examples'] = {}
    verify_examples(root, kit, cli, out['shared_examples'], args.jvm_reference)
    out['language_manual'] = verify_manual(kit, cli)
    checker = kit / 'examples/check.py'
    assert sha(checker) == sha(root / 'examples/check.py')
    checked = run([sys.executable, '-B', checker], kit,
                  dict(env, PARROT_SCHEME_CLI=str(cli)))
    expected = [case['name'] + ' 通过' for case in out['shared_examples']['cases']
                if 'cwd' in case]
    assert expected and checked.splitlines() == expected
    out['unpacked_example_check'] = dict(sha256=sha(checker), cases=expected)
    for name in ('full-std','full-nostd'):
        expected=suites(regression['logs'][name])
        log=(rebuild/(name+'.log')).read_text()
        observed=suites(log)
        targets={target:sum(names.values()) for target,names in observed.items()}
        out['test_targets'][name]=targets
        differences=compare(expected,observed)
        if differences:
            out['target_mismatches']={name:differences}
            raise ValueError(name+' 的测试目标或逐名明细与正式回归不符')
        out['test_counts'][name]=sum(targets.values())
    guide=(kit/'README.md').read_text()
    block_pattern=r'^\x60\x60\x60rust\n(.*?)^\x60\x60\x60$'
    blocks=re.findall(block_pattern,guide,re.M|re.S)
    registry_section=re.search(r'^## 在指定 Fiber 上调用宿主函数\s*\n(.*?)(?=^## |\Z)',guide,re.M|re.S)
    assert registry_section, 'SDK 文档缺少宿主注册示例'
    registry,=re.findall(block_pattern,registry_section[1],re.M|re.S)
    consumer=work/'independent-consumer'
    (consumer/'src').mkdir(parents=True)
    (consumer/'src/main.rs').write_text(registry)
    out['guide_rust_blocks']=[]
    for index,block in enumerate(blocks,1):
        out['guide_rust_blocks'].append(hashlib.sha256(block.encode()).hexdigest())
        if block==registry:
            continue
        examples=consumer/'examples'
        examples.mkdir(exist_ok=True)
        example_source=block if re.search(r'^fn main\s*\(',block,re.M) else block+'\nfn main() {}\n'
        (examples/f'guide_{index}.rs').write_text(example_source)
    (consumer/'Cargo.toml').write_text('[workspace]\n[package]\nname="sdk-host-registry-example"\nversion="0.0.0"\nedition="2024"\n'
        '[dependencies]\nparrot-scheme-rust={path='+json.dumps(str(kit/'crates/scheme'))+'}\n')
    shutil.copyfile(kit/'Cargo.lock',consumer/'Cargo.lock')
    external_cache=work/'empty-consumer-cache'
    external_cache.mkdir()
    separate=dict(os.environ,CARGO_HOME=str(external_cache),CARGO_TARGET_DIR=str(work/'consumer-target'))
    cargo=['cargo','--config',kit/'.cargo/config.toml']
    run([*cargo,'check','--offline','--all-targets'],consumer,separate)
    assert run([*cargo,'run','--offline','--locked','--quiet'],consumer,separate)=='42\n'
    embedded=work/'embedded-consumer'
    (embedded/'src').mkdir(parents=True)
    (embedded/'Cargo.toml').write_text('[workspace]\n[package]\nname="sdk-embedded-consumer"\nversion="0.0.0"\nedition="2024"\n'
        '[dependencies]\nparrot-scheme-rust={default-features=false,path='+json.dumps(str(kit/'crates/scheme'))+'}\n')
    (embedded/'src/lib.rs').write_text('#![no_std]\nuse parrot_scheme_rust::{Result, Vm};\n'
        'pub fn evaluates_to_42(vm: &mut Vm) -> Result<bool> {\n'
        '    Ok(vm.eval("(+ 40 2)")?.values == ["42"])\n}\n')
    shutil.copyfile(kit/'Cargo.lock',embedded/'Cargo.lock')
    embedded_cache=work/'empty-embedded-cache'
    embedded_cache.mkdir()
    embedded_env=dict(os.environ,CARGO_HOME=str(embedded_cache),CARGO_TARGET_DIR=str(work/'embedded-target'))
    metadata=json.loads(run([*cargo,'metadata','--offline','--format-version','1'],embedded,embedded_env))
    for package in metadata['packages']:
        manifest=Path(package['manifest_path']).resolve()
        if package['source'] is not None:
            assert manifest.is_relative_to(kit/'vendor'), manifest
        else:
            assert manifest in (kit/'crates/scheme/Cargo.toml', kit/'third_party/num-bigint-0.4.8/Cargo.toml',
                                embedded/'Cargo.toml'), manifest
    target='thumbv7em-none-eabihf'
    run([*cargo,'build','--offline','--locked','--release','--lib','--target',target],embedded,embedded_env)
    library=work/'embedded-target'/target/'release/libsdk_embedded_consumer.rlib'
    assert library.stat().st_size > 0
    out['embedded_consumer']=dict(target=target,artifact_sha256=sha(library),archive_bytes=library.stat().st_size,
                                  manifest_sha256=sha(embedded/'Cargo.toml'),source_sha256=sha(embedded/'src/lib.rs'))
    assert all(not list(p.glob('registry/src/*')) for p in (cache,external_cache,embedded_cache))
    assert source_digests(kit)==before==source_digests() and sha(kit/'README.md')==sha(root/'docs/SOURCE-SDK.md')
    artifact=root/'dist'/('parrot-scheme-'+batch+'.tar.gz')
    if args.source_receipt and (sha(source_path) != out['source_receipt']['sha256']
                                or sha(differential_path) != source['differential_sha256']
                                or sha(regression_dir/'raw.json') != source['full_sha256']):
        raise ValueError('SDK 构建期间来源或执行报告已变化')
    os.link(first,artifact)
    out.update(success=True,tests=sum(out['test_counts'].values()),source_unchanged=True,archive=str(artifact.relative_to(root)),archive_sha256=sha(artifact),
               archive_bytes=artifact.stat().st_size,example_sha256=sha(consumer/'src/main.rs'),guide_sha256=sha(kit/'README.md'),
               scope='两次独立归档逐字节相同。空缓存解包后完成 release 构建，std 与 no_std 的测试名和通过次数与正式报告一致。包外 README 示例打印 42，归档内许可文件摘要与原清单一致。')
except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
    out['error'] = str(error)
    raise
finally:
    with (e/(batch+'.json')).open('x') as stream:json.dump(out,stream,ensure_ascii=True)
print({k:out[k] for k in ('success','archive','archive_sha256')})
