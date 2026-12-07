"""用离线 SDK 的两个配置逐回调核验流式 Reader 的输入及错误位置。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile

from evidence_context import context
from run_async_signature_review import sources

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sdk', required=True)
    parser.add_argument('--batch', required=True)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or not all(
            re.fullmatch('[a-z0-9-]+', name) for name in (args.sdk, args.batch)):
        parser.error('需要指定的远端和有效批次名')
    evidence = ROOT/'docs/evidence'
    output = evidence/(args.batch+'.json')
    work = ROOT/'.env'/args.batch
    if output.exists():
        parser.error('报告已存在')
    work.mkdir()
    sdk_report = evidence/(args.sdk+'.json')
    sdk = json.loads(sdk_report.read_bytes())
    archive = ROOT/sdk['archive']
    assert sdk['success'] and sdk['source_unchanged'] and digest(archive) == sdk['archive_sha256']
    with tarfile.open(archive) as bundle:
        bundle.extractall(work, filter='data')
    kit = work/'parrot-scheme-sdk'
    fixed = sources(kit)
    assert fixed == sdk['source_digests']
    probe = ROOT/'tools/StreamReaderCallbacks.rs'
    harness = {p.name:digest(p) for p in (Path(__file__),probe)}
    result = dict(success=False, execution=context(), archive_sha256=sdk['archive_sha256'],
                  sdk_report_sha256=digest(sdk_report), source_digests=fixed, harness=harness, configurations={}, steps=[])
    env = dict(os.environ, CARGO_HOME=str(work/'empty-cache'))

    def run(args):
        step = subprocess.run(list(map(str,args)), cwd=kit, env=env, text=True, capture_output=True, timeout=600)
        result['steps'].append(dict(command=step.args, exit_code=step.returncode, stdout=step.stdout, stderr=step.stderr))
        step.check_returncode()
        return step.stdout

    try:
        for mode in ('std','nostd'):
            target = work/mode
            env['CARGO_TARGET_DIR'] = str(target)
            run(['cargo','build','--locked','--offline','-p','parrot-scheme-rust',
                 *(['--no-default-features'] if mode == 'nostd' else [])])
            lib = target/'debug'
            binary = target/'callbacks'
            run(['rustc','--edition=2024',probe,'-L','dependency='+str(lib/'deps'),'--extern',
                 'parrot_scheme_rust='+str(lib/'libparrot_scheme_rust.rlib'),'-o',binary])
            observed = dict(line.split() for line in run([binary]).splitlines())
            assert observed == {'Peek':'60','Take':'50','PASS':'210'}
            result['configurations'][mode] = dict(peeks=60,takes=50,cases=210,executable_sha256=digest(binary))
        result['source_unchanged'] = (sources(kit) == fixed and digest(archive) == sdk['archive_sha256']
                                      and harness == {p.name:digest(p) for p in (Path(__file__),probe)})
        result.update(success=result['source_unchanged'], tests=420,
                      scope='SDK 的 std 和 no_std 各 210 个输入故障位置。检查回调类别、原始错误、消费字节、列与物理行、CR 配对和失败后不再消费。')
    except (AssertionError, OSError, subprocess.SubprocessError, ValueError) as error:
        result['error'] = repr(error)
    with output.open('x') as stream:
        json.dump(result, stream, ensure_ascii=False)
    print(json.dumps({k:result.get(k) for k in ('success','tests','error')}))
    return 0 if result['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
