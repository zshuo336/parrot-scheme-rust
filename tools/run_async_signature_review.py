"""重放冻结 JVM 的异步宿主方法并逐条核对 Rust 对应测试。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET

from evidence_context import context
from run_jvm_review import digests
from run_update_regression import source_digests as sources

ROOT = Path(__file__).resolve().parents[1]
SOURCE = Path('crates/scheme/src/host_contract/async_tests.rs')
METHODS = {
    'callbackCompletionIsTypedAndResourcesRetireOnlyOnTheOwner': (
        'callback_completion_is_typed_and_resources_retire_only_on_the_owner',
        ['let token = wait', 'Number::integer(41)', '.join()', 'is_empty()', '["42"]',
         'finish(&mut vm)', '[owner]', 'is_retired()', 'Number::integer(9)']),
    'invalidAsyncValuesFailTheFiberAndCloseItsResource': (
        'invalid_async_values_fail_the_fiber_and_close_its_resource',
        ['let token = wait', 'succeed(vec![bad])', '"host-contract"', 'unwrap_err()', 'finish(&mut vm)', 'closes.load(']),
    'foreignPendingResultsCannotBeReusedByALaterInvocation': (
        'foreign_pending_results_cannot_be_reused_by_a_later_invocation',
        ['let token = wait', '["1"]', 'finish(&mut vm).unwrap()', '"host-contract"', 'unwrap_err()', 'finish(&mut vm).unwrap_err()']),
    'optionalArgumentsAndZeroResultsKeepTheirSeparateValueArity': (
        'optional_arguments_and_zero_results_keep_their_separate_value_arity',['["(() ())"]','finish(&mut vm)']),
}

def read(path):
    return json.loads(path.read_bytes())

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--batch',required=True)
    parser.add_argument('--candidate',type=Path,default=ROOT)
    args=parser.parse_args()
    candidate=args.candidate.resolve()
    if (ROOT!=(Path.home() / 'parrot/lang/scheme') or not re.fullmatch('[a-z0-9-]+',args.batch)
            or candidate!=ROOT and not candidate.is_relative_to(ROOT/'.env')):
        parser.error('需要指定远端及独立批次')
    report=ROOT/'docs/evidence'/(args.batch+'.json')
    work=ROOT/'.env'/args.batch
    work.mkdir()
    before=sources(candidate)
    reference=ROOT/'docs/progress/evidence/host-module-inventory-20261127-r02'
    raw=reference/'raw.json'
    inventory=read(raw)
    receipt=read(reference/'report.json')
    assert receipt['passed'] and receipt['source_sha256']==hashlib.sha256(raw.read_bytes()).hexdigest()
    host=ROOT/'.runtime/upstream-jvm/host-api-20261127'
    frozen=ROOT/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    expected_core=read(ROOT/'docs/evidence/jvm-reader-dot-20261127-r01.json')['source_after']
    assert inventory['success'] and digests(host)==inventory['host_sources'] and digests(frozen)==expected_core
    out=dict(success=False,execution=context(),source_digests=before,steps=[],mappings=[],inventory_sha256=receipt['source_sha256'])
    def run(command):
        cp=subprocess.run(list(map(str,command)),cwd=candidate,capture_output=True,text=True,
                          env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target')),timeout=600)
        out['steps'].append(dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr))
        cp.check_returncode()
        return cp.stdout
    try:
        old=str(ROOT/'.env/host-module-inventory-20261127-r02/classes')
        classes=work/'classes'
        classes.mkdir()
        compile_args=next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
        run([str(classes) if argument==old else argument for argument in compile_args])
        cmd=next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
        cmd=cmd[:cmd.index('--select-class')]
        ix=cmd.index('--class-path')+1
        paths=cmd[ix].split(':')
        assert paths[0]==old
        cmd[ix]=':'.join([str(classes),*paths[1:]])
        for method in METHODS:
            cmd.extend(['--select-method','parrot.lang.scheme.platform.HostRegistryTest#'+method])
        run([*cmd,'--reports-dir',work/'xml','--disable-ansi-colors','--details','summary'])
        cases=[c for file in (work/'xml').glob('TEST-*.xml') for c in ET.parse(file).getroot().findall('testcase')]
        assert len(cases)==len(METHODS) and {c.get('name').removesuffix('()') for c in cases}==set(METHODS)
        assert all(not any(c.find(tag) is not None for tag in ('failure','error','skipped')) for c in cases)
        tested=run(['cargo','test','--offline','--locked','-p','parrot-scheme-rust','--lib','host_contract::async_tests'])
        assert '7 passed; 0 failed; 0 ignored' in tested
        lines=(candidate/SOURCE).read_text().splitlines()
        for method,(test,checks) in METHODS.items():
            row=next(r for r in inventory['methods'] if r['id']=='HostRegistryTest#'+method)
            assert 'test host_contract::async_tests::'+test+' ... ok' in tested
            start=next(i for i,s in enumerate(lines) if s.startswith('fn '+test+'('))
            end=next(i for i in range(start,len(lines)) if lines[i]=='}')
            for assertion,marker in zip(row['assertions'],checks,strict=True):
                line=next(i+1 for i in range(start,end) if marker in lines[i])
                out['mappings'].append(dict(java=assertion,rust=test,file=str(SOURCE),line=line))
        out['source_unchanged']=sources(candidate)==before and digests(host)==inventory['host_sources'] and digests(frozen)==expected_core
        out.update(success=out['source_unchanged'] and len(out['mappings'])==23,tests=11,
                   scope='原始四个 JUnit 方法、七个 Rust 异步签名场景通过。23 个原登记点逐条关联到被执行的 Rust 断言及助手。')
    finally:
        with report.open('x') as stream: json.dump(out,stream,ensure_ascii=True,indent=2)
    print({k:out.get(k) for k in ('success','tests','scope')})
    return 0 if out['success'] else 1

if __name__=='__main__':
    raise SystemExit(main())
