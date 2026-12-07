"""重放 JVM 注册表执行器与撤销用例，并核对 Rust 的逐登记点对应关系。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from xml.etree import ElementTree

ROOT = (Path.home() / 'parrot/lang/scheme')
sys.path.insert(0, str(ROOT / 'tools'))
from evidence_context import context
from host_assertions import marker_lines
from run_async_signature_review import sources
from run_jvm_review import digests

METHODS = {
    'HostRegistryExecutorTest#executorEnrollsActualIdentitiesWithoutLeakingCapabilitiesToLaterExecutions':
        ('enrolls_actual_identity_without_leaking_capabilities', ['allowed.wait(', 'failure(&denied)', 'failure(&denied)',
         'trace-allowed', 'identity.matches_engine', 'executor.submit(SOURCE)', 'executor.submit(SOURCE)',
         'calls.load', 'closes.load', 'stop(&executor)']),
    'HostRegistryExecutorTest#cancellingOneBoundExecutionDoesNotRevokeASiblingsAuthority':
        ('cancelling_one_bound_execution_preserves_its_sibling', ['let first = pending.recv_timeout', 'let second = pending.recv_timeout',
         'failure(&a)', 'failure(&a)', '!first.succeed', '!b.is_finished()', 'second.succeed', 'b.wait(WAIT)',
         'resources.load', 'scopes.load', 'stop(&executor)']),
    'HostRegistryTest#revocationAndBindingCloseWakePendingCallsAndRejectLateValues':
        ('revocation_and_binding_close_wake_pending_calls', ['wait_for_host', 'cancels.load(SeqCst), 0', '!handle.succeed',
         'ErrorKind::HostPermission', 'fiber.run_slice(31).unwrap_err()', 'fiber.run_slice(31).unwrap_err()', 'closes.load', 'cancels.load(SeqCst), 1']),
    'HostRegistryTest#revocationAndCompletionRacesAlwaysRetireResourcesOnce':
        ('revocation_and_completion_races_retire_once', ['wait_for_host', 'fiber.result().unwrap().values',
         'match fiber.run_slice', 'error.kind, ErrorKind::HostPermission', '!suspension.succeed', 'suspension.is_retired',
         'closes.load', 'std::thread::scope']),
    'HostRegistryTest#revocationCancellationFailureStillClosesTheResourceAndPreservesTheFatalError':
        ('fatal_cancellation_preserves_identity_and_closes_resource', ['wait_for_host', '::ptr_eq(error.cause.as_ref().unwrap(), &cause)', 'fiber.run_slice(31).unwrap_err()',
         'fiber.run_slice(31).unwrap_err()', 'closes.load', 'fiber.cleanup_failures()']),
}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

COMMANDS = {
    'oneFiberSwitchesCommandsWithoutSharingBudgetOrIdentity': ('one_fiber_switches_commands_without_sharing_identity_or_budget',
        ['observed(&registry','finish(&f).unwrap()', 'finish(&f).unwrap()', 'log.fibers.lock()', 'first.remaining_units()', 'second.remaining_units()']),
    'nullForeignAndClosedSelectionsNeverReachTheHostBody': ('null_foreign_and_closed_selections_never_reach_the_body',
        ['observed(&registry','finish(&f).unwrap_err()', 'finish(&f).unwrap_err()', 'finish(&f).unwrap_err()', 'log.calls.load']),
    'enrollmentCannotBeReplacedForgedOrCreatedOffOwner': ('enrollment_cannot_be_replaced_forged_or_created_off_owner',
        ['r.bind(&f, auth', 'r.enroll_scoped(&f, |_| Ok(None)).err()', 's.bind(grant(&foreign', 't.spawn(|| assert_eq!', '.join()',
         'finish(&f)', 's.bind(auth).err()', 'r.enroll_scoped(&f, |_| Ok(None)).err()@last']),
    'pendingCompletionKeepsItsOriginalCommandAfterSelectionChanges': ('pending_completion_remains_with_its_original_command',
        ['call.invocation.identity.task()', 'owner, std::thread::current().id()', 'rx.recv_timeout', 'f.state(), FiberState::Waiting',
         'retired.load(SeqCst), 0', '!pending.succeed', 'finish(&f).unwrap_err()', 'finish(&f).unwrap_err()', 'finish(&f).unwrap_err()',
         'retired.load(SeqCst), 1', 'sibling.remaining_units()']),
    'anExpiredOrRevokedCommandDoesNotConsumeItsSiblingsBudget': ('expired_or_revoked_command_preserves_sibling_budget',
        ['observed(&r,', 'finish(&f).unwrap_err()', 'finish(&f).unwrap_err()', 'finish(&f).unwrap_err()', 'log.calls.load',
         'first.remaining_units()', 'second.remaining_units()']),
    'activeCommandCapacityIsSharedWithOrdinaryBindingsAndReclaimedOnClose': ('ordinary_and_command_bindings_share_live_capacity',
        ['scope.bind(g.clone()).err()', 'r.bind(&other, g.clone()).err()', 'scope.bind(g).err()']),
    'closingChildrenCannotResetTheEnrollmentLifetimeCapacity': ('closing_children_does_not_reset_lifetime_capacity',
        ['scope.bind(g).err()']),
}

DEADLINES = {
    'firstAuthorityTerminationDeterminesThePendingFailure': ('first_termination_owns_the_pending_error',
        ['f.waiting(&fiber)', '!pending.succeed', 'if expire_first {', 'fiber.run_slice(256).unwrap_err()', 'fiber.run_slice(256).unwrap_err()']),
    'successfulPublicationBeforeExpiryRemainsSuccessful': ('published_success_survives_expiry',
        ['f.waiting(&fiber)', 'assert!(pending.succeed', 'fiber.run_slice(256).unwrap()', 'fiber.result().unwrap().values']),
    'aFrozenNanosecondClockRearmsWithABoundedDelay': ('frozen_clock_rearms_at_one_millisecond',
        ['prior + Duration::from_millis(1)', '!authority.is_revoked()', 'f.tickets(), 1', 'delay <= Duration::from_millis(1)', 'assert!(authority.is_revoked())']),
    'deadlineTicketsAreRemovedOnBindingCloseAndRegistryShutdown': ('binding_and_registry_close_remove_tickets',
        ['.worker.is_none()', 'f.tickets(), 1', 'f.tickets(), 0', 'q.stopped', 'await_deadline_termination', 'q.tickets.is_empty()']),
    'aStaleTimerCannotExpireAnAuthorityAfterItsLastBindingClosed': ('stale_timer_after_final_close_cannot_expire_authority',
        ['!authority.is_revoked()', 'f.tickets(), 0']),
    'expiryAndCallbackRacesCannotPublishSuccessAfterTheDeadline': ('expiry_races_the_callback', ['race(false)']),
    'expiryAndBindingCloseRacesRetireResourcesExactlyOnce': ('expiry_races_binding_close', ['race(true)']),
}

def main():
    assert Path.cwd() == ROOT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--candidate', type=Path, default=ROOT)
    parser.add_argument('--batch', required=True)
    parser.add_argument('--suite', choices=['registry_executor', 'command_authority', 'nullable_host_result', 'host_deadlines', 'trusted_session'], default='registry_executor')
    args = parser.parse_args()
    commands = args.suite == 'command_authority'
    methods = {'CommandAuthorityTest#'+k:v for k,v in COMMANDS.items()} if commands else METHODS
    nullable = args.suite == 'nullable_host_result'
    deadlines = args.suite == 'host_deadlines'
    guard = args.suite == 'trusted_session'
    if guard:
        methods = {
            'HostDeadlineTest#trustedSessionGuardRefusesFinalEffectEvenWhenNoTimerRuns':
                ('guard_rejects_final_effect_without_timer_or_clock_advance',['clock.now(), 0','!grant.is_revoked()']),
            'HostDeadlineTest#trustedSessionGuardCancelsPendingHostWorkAtTheNextTimerCheck':
                ('timer_revokes_sealed_session_while_clock_is_frozen',['p.fiber.state(), FiberState::Waiting',
                 'p.authority.is_revoked()', 'p.fiber.run_slice(256).unwrap_err()', 'p.fiber.run_slice(256).unwrap_err()',
                 'error.kind, ErrorKind::HostPermission','p.clock.now(), 0']),
        }
        catalog = ROOT/'compat/host-mixed-assertions.json'
        reviewed = {p['id']:p for p in json.loads(catalog.read_bytes())['points'] if p['decision'] in (
            '通用宿主待迁移','通用投影待迁移并保留 UI 观察')}
    if deadlines:
        methods = {'HostDeadlineTest#'+name: mapping for name, mapping in DEADLINES.items()}
    if nullable:
        methods = {'HostRegistryTest#nullAsyncResultContainersAndElementsFailWithoutLeavingAPendingFiber':
            ('null_container_or_element_fails_and_retires_once',['fiber.state(), FiberState::Waiting','handle.succeed_nullable(values)',
            'ErrorKind::HostContract','fiber.run_slice(256).unwrap_err()', 'fiber.run_slice(256).unwrap_err()','closes.load','handle.is_retired()'])}
    candidate = args.candidate.resolve(strict=True)
    assert candidate == ROOT or candidate.is_relative_to(ROOT / '.env')
    assert re.fullmatch('[a-z0-9-]+', args.batch)
    dest = ROOT / 'docs/evidence' / (args.batch + '.json')
    if dest.exists():
        parser.error('批次已存在')
    work = ROOT / '.env' / args.batch
    work.mkdir()
    parent = ROOT / 'docs/progress/evidence/host-module-inventory-20261127-r02'
    raw = parent / 'raw.json'
    inventory = json.loads(raw.read_bytes())
    receipt = json.loads((parent / 'report.json').read_bytes())
    assert receipt['passed'] and receipt['source_sha256'] == digest(raw)
    host = ROOT / '.runtime/upstream-jvm/host-api-20261127'
    frozen = ROOT / '.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    reference = json.loads((ROOT / 'docs/evidence/jvm-reader-dot-20261127-r01.json').read_bytes())['source_after']
    before = sources(candidate)
    assert digests(host) == inventory['host_sources'] and digests(frozen) == reference
    proof = dict(success=False, execution=context(), source_digests=before, steps=[], mappings=[],
                 harness_sha256=digest(Path(__file__)), inventory_sha256=digest(raw))
    def run(cmd):
        result = subprocess.run(list(map(str, cmd)), cwd=candidate, capture_output=True, text=True,
                                env=dict(os.environ, CARGO_TARGET_DIR=str(work / 'target')), timeout=600)
        proof['steps'].append(dict(command=result.args, exit_code=result.returncode,
                                   stdout=result.stdout, stderr=result.stderr))
        result.check_returncode()
        return result.stdout
    try:
        old = str(ROOT / '.env/host-module-inventory-20261127-r02/classes')
        classes = work / 'classes'
        classes.mkdir()
        compile_cmd = next(s['command'] for s in inventory['steps'] if s['command'][0] == 'javac')
        run([str(classes) if x == old else x for x in compile_cmd])
        junit = next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
        junit = junit[:junit.index('--select-class')]
        index = junit.index('--class-path') + 1
        dirs = junit[index].split(':')
        assert dirs[0] == old
        junit[index] = ':'.join([str(classes), *dirs[1:]])
        for method in methods:
            junit.extend(['--select-method', 'parrot.lang.scheme.platform.' + method])
        run([*junit, '--reports-dir', work / 'xml', '--disable-ansi-colors', '--details', 'summary'])
        cases = [c for f in (work / 'xml').glob('TEST-*.xml') for c in ElementTree.parse(f).getroot().findall('testcase')]
        assert len(cases) == len(methods)
        assert {c.get('classname').rsplit('.', 1)[-1] + '#' + c.get('name').removesuffix('()') for c in cases} == set(methods)
        assert not any(c.find(tag) is not None for c in cases for tag in ('error', 'skipped', 'failure'))
        cargo = ['cargo', 'test', '--locked', '--offline', '-p', 'parrot-scheme-rust']
        prefix = 'host_registry::deadlines::tests::' if deadlines else ''
        result = run([*cargo, '--lib', prefix] if deadlines else [*cargo, '--test', args.suite])
        rust_count = 5 if guard else len(methods) + int(nullable) + 2 * int(deadlines)
        filtered = r'\d+' if deadlines else '0'
        assert re.search(rf'^test result: ok\. {rust_count} passed; 0 failed; 0 ignored; 0 measured; {filtered} filtered out;', result, re.M)
        if deadlines:
            assert 'test '+prefix+'worker_expires_idle_binding_without_polling ... ok' in result
            assert 'test '+prefix+'close_does_not_join_a_blocked_host_clock ... ok' in result
        if args.suite == 'registry_executor':
            name = 'host_registry::suspension::tests::marked_revocation_owns_the_slot_before_notification'
            assert 'test ' + name + ' ... ok' in run([*cargo, '--lib', name, '--', '--exact'])
        path = Path('crates/scheme/src/host_registry/deadlines/tests.rs') if deadlines else Path('crates/scheme/tests',args.suite+'.rs')
        source = (candidate / path).read_text().splitlines()
        for method, (test, markers) in methods.items():
            assert 'test ' + prefix + test + ' ... ok' in result
            start = source.index('fn ' + test + '() {')
            end = source.index('}', start)
            if nullable:
                body = source[start:end]
                assert '    run(None, 1, None);' in body and '    run(Some(vec![None]), 1, None);' in body
                start = next(i for i,line in enumerate(source) if line.startswith('fn run('))
                end = source.index('}',start)
            row = next(r for r in inventory['methods'] if r['id'] == method)
            selected = [point for point in row['assertions'] if not guard or point['id'] in reviewed]
            for point, marker in zip(selected, markers, strict=True):
                if guard:
                    assert reviewed[point['id']]['source']==point['source']
                matches = marker_lines(source, start, end, marker.removesuffix('@last'))
                if not matches:
                    raise ValueError(f"{path}: {test} 缺少断言标记 {marker!r}")
                line = matches[-1 if marker.endswith('@last') else 0]
                proof['mappings'].append(dict(java=point, rust=test, file=str(path), line=line))
        proof['source_unchanged'] = sources(candidate) == before and digests(host) == inventory['host_sources'] and digests(frozen) == reference
        if guard:
            proof['mixed_catalog_sha256']=digest(catalog)
        assert proof['source_unchanged'] and len(proof['mappings']) == (8 if guard else 24 if deadlines else 7 if nullable else 41 if commands else 43)
        proof.update(success=True, tests=len(methods)+rust_count+int(args.suite=='registry_executor'),
            scope='两个可信会话 JVM 原方法、8 个范围内登记点与 5 个 Rust 场景通过。包括守卫重入、挂起预留、结果发布和临近到期时的优先级。' if guard else
                  '七个 JVM 授权到期原方法与 24 个登记点。Rust 七个对应场景及两个定时线程测试，覆盖 140 次绑定关闭、两类各 100 轮竞争、空闲到期与时钟阻塞时的限时等待。' if deadlines else
                  '一个 JVM 原方法、7 个登记点和两个 Rust 运行场景，覆盖空容器、空元素、合法零值、多值及错误类型。' if nullable else
                 '七个 JVM 命令授权原方法、七个 Rust 包外场景、41 个原登记点。' if commands else
                  '五个 JVM 原方法、五个 Rust 包外场景和一个撤销窗口单元测试；43 个原登记点，同级执行及 100 轮并发撤销。')
    finally:
        with dest.open('x') as f:
            json.dump(proof, f, ensure_ascii=False, indent=2)
    print(proof['scope'], flush=True)

if __name__ == '__main__':
    main()
