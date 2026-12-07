"""以离线 SDK 编译包外宿主，逐点对照冻结的 JVM 宿主测试。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from xml.etree import ElementTree as ET

root = (Path.home() / 'parrot/lang/scheme')
assert Path.cwd() == root
sys.path.insert(0, str(root/'tools'))
from evidence_context import context
from host_assertions import marker_lines
from run_async_signature_review import sources
from host_sdk_consumer import configure_consumer, resolved_manifests
from run_jvm_review import digests

methods = {
    'queuedCancellationDoesNotCompileOrCreateAnAuthority': ('queued_cancellation_does_not_compile_or_enroll',
        ['pending_library(', 'rx.recv_timeout','queued.cancel()', 'queued.wait(WAIT)', 'opens.load','queued.is_finished()','first.wait(WAIT)','stop(&e)']),
    'compilationAndSetupFailuresDoNotRetainTheExecutorsCapacity': ('failed_compile_and_setup_release_capacity',
        ['failure(&invalid).kind','failure(&invalid).kind','opens.load','::ptr_eq(','failure(&denied).cause','@binding','@binding','e.submit("42")','@plan','stop(&e)','vec![enroll(&r)]).err()']),
    'foreignBindingIsRejectedWithoutRevokingItsLegitimateOwner': ('foreign_engine_binding_remains_usable_by_its_legitimate_owner',
        ['failure(&wrong).kind','failure(&wrong).kind','f.result().unwrap().values','stop(&e)']),
    'enrollmentCannotReentrantlyAcceptItsOwnCancellationThenCreateALateGrant': ('reentrant_cancel_prevents_user_code_from_running',
        ['rx.recv_timeout','failure(&handle).kind','failure(&handle).kind','effects.load','stop(&e)']),
    'cancellingOneBindingPreservesASiblingsSharedAuthorityAndPendingCall': ('cancellation_preserves_siblings_shared_authority_and_pending_call',
        ['pending_library(', 'let ap = rx.recv_timeout', 'let bp = rx.recv_timeout', 'failure(&a).kind','!shared.is_revoked()',
         '!b.is_finished()', '!ap.succeed', 'bp.succeed', 'b.wait(WAIT)', 'stop(&e)']),
    'factoryArraysAreBoundedAndCopiedBeforeTheOwnerCanObserveCallerMutations': ('binding_factory_bounds_and_snapshot_are_observable',
        ['vec![]).err()', '; 65]).err()', 'wait.lock().unwrap().recv_timeout', 'owner.recv_timeout','execution.wait(WAIT)','stop(&e)']),
    'anotherFibersBindingInTheSameEngineCannotBeAdoptedOrRevoked': ('another_fibers_binding_cannot_be_adopted_or_revoked',
        ['pending_library(', 'let pending = rx.recv_timeout', 'failure(&wrong).kind', 'failure(&wrong).kind','!original.is_finished()',
         'pending.succeed(integer(42))','original.wait(WAIT)','stop(&e)']),
}
sha=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
read=lambda p: json.loads(p.read_bytes())
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--historical-reference', action='store_true', required=True,
                    help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
parser.add_argument('--sdk', required=True, type=Path, help='同源且通过的 SDK 打包报告')
parser.add_argument('--fixture', required=True, type=Path)
parser.add_argument('--batch', required=True)
parser.add_argument('--suite', choices=['managed','mixed-deadlines','mixed-execution','mixed-cancellation'], default='managed')
args=parser.parse_args()
mixed=args.suite!='managed'
java_class='HostDeadlineTest' if args.suite=='mixed-deadlines' else 'HostExecutionTest'
catalog_path=root/'compat/host-mixed-assertions.json'
if args.suite=='mixed-deadlines':
    methods={
        'expiryWithoutAnyNewHostCallCancelsQueuesAndPreservesDispatchedOwnership':
            ('wrapped_clock_expires_idle_binding_and_releases_its_ticket',['assert!(grant.is_revoked())','next.is_none()']),
        'closingOneRegistryKeepsTheSharedAuthorityAndOtherRegistryDeadlineAlive':
            ('closing_one_registry_preserves_the_sibling_timer',['!grant.is_revoked()', 'first.await_deadline_termination', 'first.poll_deadlines().is_none()', 'assert!(grant.is_revoked())']),
        'anUnrelatedExpiredAuthorityCannotRevokeTheCurrentLease':
            ('expiry_of_an_unrelated_authority_leaves_the_owner_live',['other.is_revoked()', '!owner.is_revoked()']),
        'theProductionSchedulerExpiresIdleUiWithoutPollingAdmission':
            ('production_worker_expires_an_idle_authority',['assert!(grant.is_revoked())']),
        'expiryPublishesTimeoutButCancelAndCloseRemainOnTheOwner':
            ('timer_publishes_timeout_owner_reenters_and_retires_once',
             ['thread::current().id(), owner','on_cancel.upgrade()', 'owner, thread::current().id()', 'on_close.upgrade()',
              'fiber.state(), FiberState::Waiting','cancels.load(SeqCst), 0','closes.load(SeqCst), 0', '!pending.succeed',
              'error.kind, ErrorKind::HostTimeout','fiber.run_slice(256).unwrap_err()', 'fiber.run_slice(256).unwrap_err()',
              'cancels.load(SeqCst), 1','closes.load(SeqCst), 1','pending.is_retired()', 'worker.join().unwrap()'])
    }
if args.suite=='mixed-execution':
    methods={
        'successRetiresTheBindingAndQueuedUiBeforePublishingItsResult':
            ('successful_result_observes_retired_binding',['@body:call.identity.task()', '@body:captured.get().unwrap().execution_identity()',
             'execution.wait(WAIT)', 'execution.is_finished()', '!execution.cancel()', '!execution.is_cancellation_requested()', 'f.assert_closed()', 'f.stop()']),
        'aLanguageFailureStillClosesItsHostAdmission':
            ('language_error_closes_host_admission_and_allows_next_submission',['failure(&execution).kind', 'failure(&execution).kind',
             'f.assert_closed()', 'f.executor.submit("42")','f.stop()']),
        'aLaterFactoryFailureRollsBackPreviouslyEnrolledBindingsAndQueuedUi':
            ('later_factory_error_rolls_back_the_first_binding',['::ptr_eq(error.cause.as_ref().unwrap(), &cause)', 'failure(&execution)', 'f.assert_closed()',
             'f.effects.load', 'f.executor.submit("42")','f.stop()']),
        'duplicateBindingFactoriesFailAndRetireTheBindingTheyAlreadyOwn':
            ('duplicate_binding_is_rejected_and_closed',['failure(&execution).kind','failure(&execution).kind','f.assert_closed()','f.stop()']),
        'aFatalLaterFactoryFailureAlsoRollsBackTheEarlierUiBinding':
            ('fatal_factory_error_preserves_termination_identity',['::ptr_eq(error.cause.as_ref().unwrap(), &original)','failure(&execution)','f.executor.await_termination',
             '::ptr_eq(stopped.cause.as_ref().unwrap(), &original)','f.assert_closed()','f.stop()']),
    }
if args.suite=='mixed-cancellation':
    methods={
        'cancellationRevokesTheQueueBeforeReturningAndAwaitsOwnerSideResourceRetirement':
            ('cancellation_waits_for_owner_cleanup', ['call.pending(', 'thread::current().id(), owner',
             'weak.upgrade()', 'released.lock()', 'receive.recv_timeout', 'assert!(execution.cancel()', 'assert!(r.poll_deadlines().is_none())',
             'execution.is_cancellation_requested()', '!execution.cancel()', 'started.recv_timeout', '!execution.is_finished()',
             '!pending.succeed', 'assert_cancelled(&execution)', 'closes.load', 'cancels.load', 'stop(&e)']),
        'cancellingADispatchedActionDoesNotReleaseItsExternalOwnership':
            ('closing_running_task_retires_pending_registration', ['pending_library(', 'rx.recv_timeout', 'assert_cancelled(&execution)',
             'r.poll_deadlines().is_none()', 'stop(&e)']),
        'cancellationWaitsForEnrollmentThenClosesTheActuallyCreatedBinding':
            ('cancellation_blocks_until_enrollment_hands_over_the_binding', ['pending_library(', 'released.lock()', 'enrolling.recv_timeout',
             'cancelling.recv_timeout', 'cancelled.recv_timeout(Duration::from_millis(50))', 'assert!(cancelled.recv_timeout',
             'r.poll_deadlines().is_none()', 'assert_cancelled(&execution)', 'stop(&e)', 'worker.join()']),
        'rawShutdownDuringEnrollmentRetiresTheBindingWithoutRunningUserCode':
            ('executor_shutdown_during_enrollment_prevents_user_effects', ['released.lock()', 'enrolled.recv_timeout', 'e.await_termination',
             'matches!(result, Err(AwaitError::Cancelled))', 'effects.load','r.poll_deadlines().is_none()', 'stop(&e)']),
        'cancellationAndCompletionRacesAlwaysRetireTheUiQueueAndResourcesOnce':
            ('concurrent_cancel_and_complete_retire_each_resource_once', ['call.pending(', 'receive.recv_timeout', 'done.values, ["42"]',
             'ErrorKind::Cancelled | ErrorKind::HostPermission', 'Err(AwaitError::Failure(error))', 'r.poll_deadlines().is_none()',
             'closes.load', '!pending.succeed', 'stop(&e)', 'complete.join()']),
        'cancellationClosesEveryRegistryBindingOfTheSameFiber':
            ('cancellation_retires_two_registries_and_preserves_shared_authority', ['captured.get().unwrap().execution_identity()',
             'call.pending(', 'receive.recv_timeout', 'assert_cancelled(&execution)', 'assert!(a.poll_deadlines().is_none())',
             'assert!(b.poll_deadlines().is_none())', '!shared.get().unwrap().is_revoked()', '!pending.succeed', 'stop(&e)']),
    }
if mixed:
    points={row['id']:row for row in read(catalog_path)['points'] if row['decision'] in ('通用宿主待迁移','通用投影待迁移并保留 UI 观察')}
assert re.fullmatch('[a-z0-9-]+',args.batch)
src=args.fixture.resolve(strict=True)
sdk_report=args.sdk.resolve(strict=True)
assert src.is_relative_to(root) and sdk_report.is_relative_to(root/'docs/evidence')
sdk=read(sdk_report)
archive=root/sdk['archive']
assert sdk['success'] and sha(archive)==sdk['archive_sha256']
before=sources(root)
assert before==sdk['source_digests']
e=root/'docs/evidence'
w=root/'.env'/args.batch
w.mkdir()
raw=root/'docs/progress/evidence/host-module-inventory-20261127-r02/raw.json'
inventory=read(raw)
assert read(raw.with_name('report.json'))['source_sha256']==sha(raw)
host=root/'.runtime/upstream-jvm/host-api-20261127'
core=root/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
expected_core=read(e/'jvm-reader-dot-20261127-r01.json')['source_after']
assert digests(host)==inventory['host_sources'] and digests(core)==expected_core
proof=dict(success=False,execution=context(),source_digests=before,archive_sha256=sha(archive),
           fixture_sha256=sha(src),harness_sha256=sha(Path(__file__)),inventory_sha256=sha(raw),steps=[],mappings=[])
if mixed:
    proof['mixed_catalog_sha256']=sha(catalog_path)
consumer=w/'consumer'
consumer.mkdir()
env=dict(os.environ,CARGO_TARGET_DIR=str(w/'target'),CARGO_HOME=str(w/'empty-cargo'))
def run(cmd,cwd=consumer,negative=False):
    cp=subprocess.run(list(map(str,cmd)),cwd=cwd,env=env,capture_output=True,text=True,timeout=600)
    proof['steps'].append(dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr))
    if negative:
        assert cp.returncode!=0
        return cp.stderr
    cp.check_returncode()
    return cp.stdout
try:
    old=str(root/'.env/host-module-inventory-20261127-r02/classes')
    classes=w/'classes'
    classes.mkdir()
    compiler=next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
    run([str(classes) if a==old else a for a in compiler])
    junit=next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
    junit=junit[:junit.index('--select-class')]
    ix=junit.index('--class-path')+1
    paths=junit[ix].split(':')
    assert paths[0]==old
    junit[ix]=':'.join([str(classes),*paths[1:]])
    for method in methods:
        junit+=['--select-method','parrot.lang.scheme.platform.'+java_class+'#'+method]
    run([*junit,'--reports-dir',w/'xml','--disable-ansi-colors','--details','summary'])
    cases=[c for f in (w/'xml').glob('TEST-*.xml') for c in ET.parse(f).getroot().findall('testcase')]
    assert len(cases)==len(methods) and {c.get('name').removesuffix('()') for c in cases}==set(methods)
    assert all(c.get('classname')=='parrot.lang.scheme.platform.'+java_class and all(c.find(k) is None for k in ('error','failure','skipped')) for c in cases)
    run(['tar','-xzf',archive,'-C',w])
    kit=w/'parrot-scheme-sdk'
    assert sources(kit)==before
    (consumer/'tests').mkdir()
    shutil.copyfile(src,consumer/'tests'/src.name)
    extra_cases=0
    if args.suite=='mixed-cancellation':
        support=src.with_name('managed.rs')
        proof['support_sha256']=sha(support)
        shutil.copyfile(support,consumer/'tests'/support.name)
        extra_cases=len(re.findall(r'^#\[test\]$',support.read_text(),re.M))
        assert extra_cases==7
    (consumer/'Cargo.toml').write_text('[workspace]\n[package]\nname="managed-execution-consumer"\nversion="0.0.0"\nedition="2024"\n[dependencies]\nparrot-scheme-rust={path='+json.dumps(str(kit/'crates/scheme'))+'}\n')
    shutil.copyfile(kit/'Cargo.lock',consumer/'Cargo.lock')
    expected = configure_consumer(kit, consumer)
    cargo=['cargo']
    run([*cargo,'check','--offline','--tests'])
    metadata = json.loads(run([*cargo,'metadata','--offline','--locked','--format-version','1']))
    proof['resolved_manifests'] = resolved_manifests(metadata, expected)
    out=run([*cargo,'test','--offline','--locked','--test',src.stem])
    assert f'{len(methods)+extra_cases} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' in out
    run([*cargo,'clippy','--offline','--locked','--all-targets','--','-D','warnings'])
    deps=w/'target/debug/deps'
    lib,=deps.glob('libparrot_scheme_rust-*.rlib')
    rustc=['rustc','--edition=2024','--crate-type=lib','--emit=metadata','--error-format=json','--extern','parrot_scheme_rust='+str(lib),'-L','dependency='+str(deps),'--out-dir',w]
    diagnostics={}
    for key,template,valid,invalid in ([] if mixed else [
        ('binding','use std::sync::Arc; use parrot_scheme_rust::{Fiber,Result,host_bindings::BindingFactory,host_registry::Binding}; pub struct Test; impl BindingFactory for Test { fn open(&self,_:&Fiber)->Result<Arc<Binding>> { BODY } }','unimplemented!()','Ok(None)'),
        ('plan','use parrot_scheme_rust::host_bindings::HostBindings; pub fn sample(){let _=HostBindings::new(BODY);}','Vec::new()','None')]):
        file=w/(key+'.rs')
        file.write_text(template.replace('BODY',valid))
        run([*rustc,file])
        file.write_text(template.replace('BODY',invalid))
        error=run([*rustc,file],negative=True)
        parsed=[json.loads(s) for s in error.splitlines()]
        codes=[msg['code']['code'] for msg in parsed if msg.get('code') and msg.get('level')=='error']
        assert codes==['E0308']
        diagnostics[key]=dict(code=codes[0],source=file.read_text(),diagnostic=error)
    lines=src.read_text().splitlines()
    for name,(test,markers) in methods.items():
        row=next(x for x in inventory['methods'] if x['id']==java_class+'#'+name)
        assert 'test '+test+' ... ok' in out
        start=lines.index('fn '+test+'() {');end=lines.index('}',start)
        selected=[a for a in row['assertions'] if not mixed or a['id'] in points]
        for point,marker in zip(selected,markers,strict=True):
            item=dict(java=point,rust=test)
            if mixed:
                review=points[point['id']]
                assert review['source']==point['source'] and review['line']==point['line']
                item.update(decision=review['decision'],basis=review['basis'])
            if marker.startswith('@body:'):
                assert any('f.submit(CALL' in line for line in lines[start:end])
                loc,=[i+1 for i,line in enumerate(lines) if marker.removeprefix('@body:') in line]
                item.update(file=src.name,line=loc)
            elif marker.startswith('@'):
                item.update(type_check=diagnostics[marker[1:]])
            else:
                positions=marker_lines(lines, start, end, marker)
                if not positions:
                    raise ValueError(f"{src}: {test} 缺少断言标记 {marker!r}")
                item.update(file=src.name,line=positions[0])
            proof['mappings'].append(item)
    proof['source_unchanged']=before==sources(root)==sources(kit) and sha(src)==proof['fixture_sha256'] and digests(host)==inventory['host_sources'] and digests(core)==expected_core
    count={'mixed-deadlines':24,'mixed-execution':29,'mixed-cancellation':57,'managed':52}[args.suite]
    assert proof['source_unchanged'] and len(proof['mappings'])==count
    assert not mixed or sha(catalog_path)==proof['mixed_catalog_sha256']
    if extra_cases:
        assert sha(support)==proof['support_sha256']==sha(consumer/'tests'/support.name)
    proof.update(success=True,tests=2*len(methods)+extra_cases if mixed else 18,
                 scope=f'{len(methods)} 个 JVM 混合原方法与 {len(methods)} 个包外 SDK 场景，逐一核对其中的 {count} 个通用登记点，保留原 UI 观察。' if mixed else '已发布候选 SDK 解包、空缓存下包外七项运行测试及两个编译期正反例；七个冻结 JVM 原方法、52 个登记点。')
finally:
    with (e/(args.batch+'.json')).open('x') as f:json.dump(proof,f,ensure_ascii=False)
print(proof['scope'])
