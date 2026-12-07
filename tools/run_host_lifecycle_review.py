"""执行冻结 JUnit 与 Rust 宿主管理和绑定回收测试，并记录逐断言对应关系。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

root=(Path.home() / 'parrot/lang/scheme')
assert Path.cwd()==root
sys.path.insert(0,str(root/'tools'))
from evidence_context import context
from host_assertions import marker_lines
from run_async_signature_review import sources
from run_jvm_review import digests

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--historical-reference', action='store_true', required=True,
                    help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
parser.add_argument('--candidate',type=Path,default=root)
parser.add_argument('--batch',required=True)
args=parser.parse_args()
candidate=args.candidate.resolve(strict=True)
assert candidate==root or candidate.is_relative_to(root/'.env')
assert re.fullmatch('[a-z0-9-]+',args.batch)
work=root/'.env'/args.batch
work.mkdir()
parent=root/'docs/progress/evidence/host-module-inventory-20261127-r02'
raw=parent/'raw.json'
sha=lambda path:hashlib.sha256(path.read_bytes()).hexdigest()
inventory=json.loads(raw.read_bytes())
receipt=json.loads((parent/'report.json').read_bytes())
assert receipt['passed'] and receipt['source_sha256']==sha(raw)
host=root/'.runtime/upstream-jvm/host-api-20261127'
frozen=root/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
ref=json.loads((root/'docs/evidence/jvm-reader-dot-20261127-r01.json').read_bytes())['source_after']
assert digests(frozen)==ref and digests(host)==inventory['host_sources']
managed={
    'scopeRetiresOnItsTerminalOwnerBeforeSuccessIsVisible':('scope_retires_on_terminal_owner_before_success_is_visible',
        ['FiberState::Ready','!cancelled()','current().id(), owner','fiber.is_terminal()','handle.wait(WAIT)',
         'retired.load','!handle.cancel()','retired.load@2','stop(&executor)']),
    'offOwnerCancelRevokesBeforeReturningAndActualOwnerRetiresOnce':('off_owner_cancel_revokes_before_returning_and_owner_retires_once',
        ['assert_ne!(std::thread','assert_eq!(std::thread','fiber.is_terminal()','opened.recv_timeout','assert!(handle.cancel()',
         'revoked.load','matches!(handle.wait(','retired.load','!handle.cancel()','revoked.load@2','stop(&executor)']),
    'compileAndOpenFailureDoNotInventRetirementOrLeakCapacity':('compile_and_open_failure_preserve_capacity',
        ['matches!(invalid.wait(','opened.load','::ptr_eq(error.cause.as_ref().unwrap(), &expected)','matches!(failed.wait(','@type','@type','executor.submit("42")','stop(&executor)']),
    'failedRetirementIsReturnedAsFailureInsteadOfSuccessfulValue':('failed_retirement_is_published_as_failure',
        ['::ptr_eq(error.cause.as_ref().unwrap(), &expected)','matches!(handle.wait(','stop(&executor)']),
}
bindings={
    'controlRevocationDoesNotRunRetirementAndForeignCloseIsRejected':('control_revocation_does_not_retire_and_foreign_close_is_rejected',
        ['foreign.close().unwrap_err()','history.lock().unwrap().is_empty()','["one"]','worker.join().unwrap()']),
    'partialSetupFailureRetiresAcceptedResourcesInReverseOrder':('partial_setup_retires_accepted_resources_in_reverse_order',
        ['factory(&engine, "a"','factory(&engine, "b"','failure.message','plan.open(&fiber','["b", "a"]']),
    'fatalRetirementFailureDoesNotSkipOtherOwnersAndIsPreserved':('fatal_retirement_preserves_identity_and_runs_other_owners',
        ['factory(&engine, "a"','factory(&engine, "b"','::ptr_eq(&cause, failure.cause.as_ref().unwrap())','scope.close().unwrap_err()','["b", "a"]','history.lock().unwrap().len()']),
}
methods={}
for java_class, suite, group in [('ManagedHostExecutionTest','managed_host_execution',managed),
                                ('HostBindingsRetirementTest','host_bindings',bindings)]:
    for name,(test,markers) in group.items():
        methods[java_class+'#'+name]=(suite,test,markers)
before=sources(candidate)
result=dict(success=False,execution=context(),source_digests=before,inventory_sha256=sha(raw),harness_sha256=sha(Path(__file__)),steps=[],mappings=[])
def run(cmd, negative=False):
    p=subprocess.run(list(map(str,cmd)),cwd=candidate,env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target')),
                     capture_output=True,text=True,timeout=600)
    result['steps'].append(dict(command=p.args,exit_code=p.returncode,stdout=p.stdout,stderr=p.stderr))
    if negative:
        assert p.returncode!=0
        return p.stderr
    p.check_returncode()
    return p.stdout
try:
    old=str(root/'.env/host-module-inventory-20261127-r02/classes')
    classes=work/'classes'
    classes.mkdir()
    compile_args=next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
    run([str(classes) if x==old else x for x in compile_args])
    cmd=next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
    cmd=cmd[:cmd.index('--select-class')]
    ix=cmd.index('--class-path')+1
    paths=cmd[ix].split(':');assert paths[0]==old
    cmd[ix]=':'.join([str(classes),*paths[1:]])
    for method in methods:
        cmd.extend(['--select-method','parrot.lang.scheme.platform.'+method])
    run([*cmd,'--reports-dir',work/'xml','--disable-ansi-colors','--details','summary'])
    cases=[c for f in (work/'xml').glob('TEST-*.xml') for c in ET.parse(f).getroot().findall('testcase')]
    executed={c.get('classname').rsplit('.',1)[-1]+'#'+c.get('name').removesuffix('()') for c in cases}
    assert len(cases)==len(methods) and executed==set(methods)
    assert not any(c.find(tag) is not None for c in cases for tag in ('error','skipped','failure'))
    tests=run(['cargo','test','--offline','--locked','-p','parrot-scheme-rust','--test','managed_host_execution','--test','host_bindings'])
    assert tests.count('6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out')==2
    build=run(['cargo','build','--offline','--locked','-p','parrot-scheme-rust','--message-format=json'])
    libs=[f for line in build.splitlines() if (m:=json.loads(line)).get('reason')=='compiler-artifact' and
          m['target']['name']=='parrot_scheme_rust' for f in m['filenames'] if f.endswith('.rlib')]
    lib,=libs
    rustc=['rustc','--edition=2024','--crate-type=lib','--emit=metadata','--error-format=json',
           '--extern','parrot_scheme_rust='+lib,'-L','dependency='+str(work/'target/debug/deps'),'--out-dir',work]
    template='use parrot_scheme_rust::{SchemeExecutor,host_execution::{HostExecution,ManagedScope}};\npub fn sample(e:&SchemeExecutor) {HostExecution::submit_managed(e,"42",100,vec!["s".into()],|_,_| Ok(EXPR)).unwrap();}'
    probe=work/'consumer.rs'
    probe.write_text(template.replace('EXPR','ManagedScope::new(||Ok(()),|_|Ok(()))'))
    run([*rustc,probe])
    probe.write_text(template.replace('EXPR','None'))
    diagnostic=run([*rustc,probe],negative=True)
    errors=[d for line in diagnostic.splitlines() if (d:=json.loads(line)).get('code') and d['level']=='error']
    assert len(errors)==1 and errors[0]['code']['code']=='E0308' and 'ManagedScope' in errors[0]['rendered']
    for method,(suite,test,markers) in methods.items():
        file=Path('crates/scheme/tests',suite+'.rs')
        lines=(candidate/file).read_text().splitlines()
        assert 'test '+test+' ... ok' in tests
        first=next(i for i,s in enumerate(lines) if s.startswith('fn '+test+'('))
        end=next(i for i in range(first,len(lines)) if lines[i]=='}')
        row=next(r for r in inventory['methods'] if r['id']==method)
        for point,marker in zip(row['assertions'],markers,strict=True):
            proof=dict(java=point,rust=test)
            if marker=='@type':proof.update(diagnostic='E0308',consumer=probe.read_text(),scope='Rust 类型系统拒绝空作用域；JVM 为空值运行期拒绝')
            else:
                positions=marker_lines(lines, first, end, marker.removesuffix('@2'))
                proof.update(file=str(file),line=positions[1 if marker.endswith('@2') else 0])
            result['mappings'].append(proof)
    result['source_unchanged']=before==sources(candidate) and digests(frozen)==ref and digests(host)==inventory['host_sources']
    result.update(success=result['source_unchanged'] and len(result['mappings'])==46,tests=21,
        scope='同源重放七个 JVM 原方法、12 个 Rust 运行场景和包外正反例。46 个原登记点中的两个空作用域位置由同一编译期诊断覆盖。')
finally:
    with (root/'docs/evidence'/(args.batch+'.json')).open('x') as stream:json.dump(result,stream,ensure_ascii=False)
print(result['success'],len(result['mappings']))
assert result['success']
