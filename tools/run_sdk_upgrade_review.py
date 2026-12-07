"""在远端核对两版源码 SDK 的静态嵌入、同一业务调用方切换 CLI，以及 JVM 原始升级用例。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tarfile
import tempfile

from current_jvm import extract_current
from evidence_context import context
from host_sdk_consumer import configure_consumer, resolved_manifests
from jvm_cli_artifacts import current_cli_identity, reviewed_artifacts
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args, cwd, env=None):
    return subprocess.run(list(map(str, args)), cwd=cwd, env=env, capture_output=True, timeout=900)


def checked(args, cwd, env=None):
    proc = run(args, cwd, env)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} ({proc.returncode}): {proc.stderr.decode(errors="replace")}')
    return proc.stdout


def prepare(receipt, directory, client_source):
    report = json.loads(receipt.read_bytes())
    archive = (ROOT / report['archive']).resolve(strict=True)
    archive.relative_to(ROOT / 'dist')
    if not report['success'] or not report['source_unchanged'] or sha(archive) != report['archive_sha256']:
        raise ValueError('SDK 归档与成功报告不符')
    directory.mkdir()
    with tarfile.open(archive) as tree:
        tree.extractall(directory, filter='data')
    kit = directory / 'parrot-scheme-sdk'
    if source_digests(kit) != report['source_digests']:
        raise ValueError('解包源码与 SDK 报告不符')
    env = dict(os.environ, CARGO_HOME=str(directory/'cache'), CARGO_TARGET_DIR=str(directory/'target'))
    checked(['cargo','build','--locked','--offline','--bin','parrot-scheme-rust'], kit, env)
    cli = directory / 'target/debug/parrot-scheme-rust'
    consumer = directory / 'consumer'
    consumer.mkdir()
    expected = configure_consumer(kit, consumer)
    shutil.copyfile(client_source, consumer/'client.rs')
    (consumer/'Cargo.toml').write_text(
        '[workspace]\n[package]\nname="upgrade-client"\nversion="0.0.0"\nedition="2024"\n'
        '[[bin]]\nname="upgrade-client"\npath="client.rs"\n[dependencies]\nparrot-scheme-rust={path='
        +json.dumps(str(kit/'crates/scheme'))+'}\n')
    shutil.copyfile(kit/'Cargo.lock', consumer/'Cargo.lock')
    checked(['cargo','metadata','--offline','--format-version','1'],consumer,env)
    meta = checked(['cargo','metadata','--locked','--offline','--format-version','1'],consumer,env)
    dependencies = resolved_manifests(json.loads(meta), expected)
    checked(['cargo','build','--locked','--offline'],consumer,env)
    client = directory/'target/debug/upgrade-client'
    shared = report['shared_examples']
    junit = ROOT / 'docs/evidence' / (shared['java_reference']+'.json')
    if sha(junit) != shared['java_reference_sha256']:
        raise ValueError('SDK 中的 JVM 参考报告已变化')
    jar = ROOT / '.env/jvm-review' / junit.stem / 'scheme-cli.jar'
    artifacts = reviewed_artifacts(ROOT, jar, json.loads(junit.read_bytes()))
    if artifacts != shared['cli_artifacts'] or sha(jar) != shared['jar_sha256']:
        raise ValueError('JVM 制品与 SDK 参考不同')
    info = dict(sdk=report['archive'], archive_sha256=sha(archive), receipt_sha256=sha(receipt),
                jvm_revision=shared['revision'], jar_sha256=sha(jar), client_sha256=sha(client),
                cli_sha256=sha(cli), resolved_dependencies=dependencies, client_source_sha256=sha(consumer/'client.rs'))
    return info, client, cli, jar


def verify(old, new, work, report):
    client_source = ROOT / 'compat/embedding-examples/upgrade.rs'
    inputs = [old, new, client_source, Path(__file__)]
    before = {str(p.relative_to(ROOT)):sha(p) for p in inputs}
    reference = current_cli_identity(ROOT)
    tree, manifest = extract_current(work)
    java_source = tree/'testkit/java/parrot/lang/scheme/testkit/SdkUpgradeClient.java'
    resources = []
    for label, path in [('old',old),('new',new)]:
        print(f'正在离线构建 {label} SDK 的调用方和 CLI', flush=True)
        resources.append(prepare(path, work/label, client_source))
    prior, upgraded = (r[0] for r in resources)
    if upgraded['jar_sha256'] != reference['java_jar_sha256'] or upgraded['jvm_revision'] != manifest['base_commit']:
        raise ValueError('新版 SDK 与当前 JVM 不匹配')
    if any(prior[k]==upgraded[k] for k in ('archive_sha256','jar_sha256','cli_sha256','client_sha256')):
        raise ValueError('升级验收需要可区分的两版制品')
    classes = work/'classes'
    classes.mkdir()
    klass = 'parrot.lang.scheme.testkit.SdkUpgradeClient'
    checked(['javac','--release','11','-cp',resources[0][3],'-d',classes,java_source],work)
    bytecode = classes/(klass.replace('.','/')+'.class')
    report.update(versions=[prior,upgraded], jvm_reference=reference, inputs=before,
                  java_source_sha256=sha(java_source),class_sha256=sha(bytecode))
    nonce = secrets.token_hex(12)
    for mode in ('java','rust-cli','rust-embedded'):
        data = work/(mode+'-state')
        data.mkdir()
        for stage, index in enumerate((0,1,0),1):
            info, client, cli, jar = resources[index]
            if mode=='java':
                args=['java','-cp',os.pathsep.join(map(str,(classes,jar))),klass,jar,data,stage,nonce]
                caller, engine = bytecode, jar
            elif mode=='rust-cli':
                caller, engine = resources[0][1], cli
                args=[caller,data,stage,nonce,engine]
            else:
                caller = engine = client
                args=[caller,data,stage,nonce]
            row = dict(mode=mode, stage=stage, version=('old','new')[index],
                       caller_sha256=sha(caller),runtime_sha256=sha(engine))
            report['stages'].append(row)
            proc = run(args,work)
            row.update(exit_code=proc.returncode,stdout=proc.stdout.decode(),stderr=proc.stderr.decode())
            for n in range(1,stage+1):
                expected='('+' '.join(f'("{nonce}" {i})' for i in range(n,0,-1))+')'
                actual=(data/f'state-{n}.ss').read_bytes()
                if actual != expected.encode():
                    raise ValueError(f'{mode} 第 {stage} 阶段状态 {n} 不符')
            if proc.returncode or proc.stderr or proc.stdout != (expected+'\n').encode():
                raise ValueError(f'{mode} 第 {stage} 阶段输出不符')
            row['state_files']={p.name:p.read_text(encoding='utf-8') for p in sorted(data.iterdir())}
            row['state_sha256']={p.name:sha(p) for p in sorted(data.iterdir())}
            row['passed']=True
    assert sha(bytecode)==report['class_sha256'] and current_cli_identity(ROOT)==reference
    for receipt,(info,client,cli,jar) in zip((old,new),resources):
        assert sha(client)==info['client_sha256'] and sha(cli)==info['cli_sha256'] and sha(jar)==info['jar_sha256']
        assert sha(ROOT/info['sdk'])==info['archive_sha256'] and sha(receipt)==info['receipt_sha256']
    assert before=={str(p.relative_to(ROOT)):sha(p) for p in inputs}
    for stage in range(3):
        rows=report['stages'][stage::3]
        assert len({r['stdout'] for r in rows})==1 and all(r['state_sha256']==rows[0]['state_sha256'] for r in rows)
    assert len({r['caller_sha256'] for r in report['stages'] if r['mode']=='rust-cli'})==1
    report.update(success=True,tests=9,scope='旧版、新版、回退的三个独立进程。原始 Java 客户端字节固定；Rust CLI 模式固定旧调用方，静态嵌入模式分别链接同一份 Rust 源码。每阶段核对全部历史文件。')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ('old','new','report'):
        parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or any(p.resolve().parent != ROOT/'docs/evidence' for p in vars(args).values()):
        parser.error('请在指定远端使用项目证据目录')
    with args.report.open('x') as out:
        record=dict(success=False,execution=context(),stages=[])
        try:
            with tempfile.TemporaryDirectory(dir=ROOT/'.env') as stage:
                verify(args.old.resolve(strict=True),args.new.resolve(strict=True),Path(stage),record)
        except Exception as error:
            record['error']=str(error)
            raise
        finally:
            json.dump(record,out,indent=2,ensure_ascii=False)
    print('通过全部 9 个阶段')


if __name__=='__main__':
    main()
