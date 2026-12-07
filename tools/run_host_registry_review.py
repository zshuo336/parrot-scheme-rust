"""重放 JVM 原方法并校验 Rust Fiber 注册表的调用、错误、费用和身份。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET

from evidence_context import context
from run_async_signature_review import sources
from run_jvm_review import digests

ROOT = Path(__file__).resolve().parents[1]
FILE = Path('crates/scheme/tests/host_registry.rs')
ERROR = ['unwrap_err()', 'finish(&fiber)']
METHODS = {
    'unboundCallsAreDeniedBeforeTheHostBodyRuns':
        ('unbound_calls_are_denied_before_the_host_body_runs',['"host-permission"',*ERROR,'calls.load']),
    'actualInvocationIdentityAndTypedMultipleValuesReachTheRegisteredHost':
        ('actual_invocation_identity_and_typed_multiple_values',['assert_eq!(finish','finish(&fiber)', 'owns_execution', 'same_fiber', 'same_generation',
            'Arc::ptr_eq','trace.as_ref()', 'operation > 0','source.unwrap()', 'remaining_units()', '@readonly']),
    'missingCapabilityAndExhaustedBudgetDoNotInvokeTheBody':
        ('missing_capability_and_exhausted_budget_do_not_invoke_the_body',['"host-permission"',*ERROR,'calls.load','"host-budget"',*ERROR,'calls.load']),
    'badArgumentTypesAndSizesAreRejectedBeforeChargingTheBudget':
        ('bad_argument_types_and_sizes_do_not_charge',['"host-contract"',*ERROR,'remaining_units()', 'calls.load']),
    'aClosedBindingCannotBeReenrolledOrUsedToAdoptAnotherEnginesAuthority':
        ('closed_binding_cannot_be_reenrolled_or_adopted',['ErrorKind::Range','ErrorKind::State','ErrorKind::State@2','"host-permission"',*ERROR]),
    'authorityExpiryUsesItsMonotonicClockAndDoesNotSpendBudget':
        ('authority_expiry_uses_wrapping_monotonic_time_without_spending',['"host-timeout"',*ERROR,'remaining_units()']),
    'mainThreadEntryIsRejectedBeforeChargingOrCallingTheDriver':
        ('main_thread_is_rejected_before_spending_or_calling',['"host-thread"',*ERROR,'remaining_units()', 'calls.load']),
    'capturedProceduresDoNotCacheRevokedAuthority':
        ('closures_do_not_cache_revoked_authority',['assert_eq!(fiber.state()', '.succeed(vec!', '["revoked"]','finish(&fiber)', 'calls.load']),
    'synchronousFunctionsCannotSuspendAndClosedRegistriesDenyCalls':
        ('synchronous_cannot_suspend_and_closed_registry_denies_calls',['"host-contract"',*ERROR,'ErrorKind::State','"host-permission"', 'finish(&denied).unwrap_err()', 'finish(&denied)']),
    'capabilitiesAreNotImplicitlyAvailableToExpansionFibers':
        ('expansion_fibers_have_no_implicit_binding',['assert!(result.is_err())', 'calls.load']),
}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--candidate', type=Path, default=ROOT)
    parser.add_argument('--batch',required=True)
    args=parser.parse_args()
    candidate=args.candidate.resolve()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or not re.fullmatch('[a-z0-9-]+',args.batch) or not (candidate==ROOT or candidate.is_relative_to(ROOT/'.env')):
        parser.error('需要指定远端及独立批次')
    work=ROOT/'.env'/args.batch
    dest=ROOT/'docs/evidence'/(args.batch+'.json')
    if dest.exists(): parser.error('报告已存在')
    work.mkdir()
    parent=ROOT/'docs/progress/evidence/host-module-inventory-20261127-r02'
    raw=(parent/'raw.json').read_bytes()
    receipt=json.loads((parent/'report.json').read_bytes())
    assert receipt['passed'] and receipt['source_sha256']==hashlib.sha256(raw).hexdigest()
    inventory=json.loads(raw)
    frozen=ROOT/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    core=json.loads((ROOT/'docs/evidence/jvm-reader-dot-20261127-r01.json').read_bytes())['source_after']
    host=ROOT/'.runtime/upstream-jvm/host-api-20261127'
    assert digests(frozen)==core and digests(host)==inventory['host_sources']
    before=sources(candidate)
    out=dict(success=False,execution=context(),source_digests=before,inventory_sha256=receipt['source_sha256'],
             harness_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),steps=[],mappings=[])
    def run(cmd,negative=False):
        cp=subprocess.run(list(map(str,cmd)),cwd=candidate,capture_output=True,text=True,
                          env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target')),timeout=600)
        out['steps'].append(dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr))
        if negative:
            assert cp.returncode!=0
            return cp.stderr
        cp.check_returncode()
        return cp.stdout
    try:
        classes=work/'classes'
        classes.mkdir()
        old=str(ROOT/'.env/host-module-inventory-20261127-r02/classes')
        javac=next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
        run([str(classes) if x==old else x for x in javac])
        cmd=next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
        cmd=cmd[:cmd.index('--select-class')]
        ix=cmd.index('--class-path')+1
        paths=cmd[ix].split(':')
        assert paths[0]==old
        cmd[ix]=':'.join([str(classes),*paths[1:]])
        for method in METHODS: cmd.extend(['--select-method','parrot.lang.scheme.platform.HostRegistryTest#'+method])
        run([*cmd,'--reports-dir',work/'xml','--disable-ansi-colors','--details','summary'])
        cases=[c for f in (work/'xml').glob('TEST-*.xml') for c in ET.parse(f).getroot().findall('testcase')]
        assert len(cases)==10 and {c.get('name').removesuffix('()') for c in cases}==set(METHODS)
        assert all(not any(c.find(tag) is not None for tag in ('failure','error','skipped')) for c in cases)
        tests=run(['cargo','test','--offline','--locked','-p','parrot-scheme-rust','--test','host_registry'])
        assert '12 passed; 0 failed; 0 ignored' in tests
        build=run(['cargo','build','--locked','--offline','-p','parrot-scheme-rust','--message-format=json'])
        libs=[Path(f) for line in build.splitlines() if (m:=json.loads(line)).get('reason')=='compiler-artifact'
              and m['target']['name']=='parrot_scheme_rust' for f in m['filenames'] if f.endswith('.rlib')]
        assert len(libs)==1
        rustc=['rustc','--edition=2024','--crate-type=lib','--emit=metadata','--error-format=json',
               '--extern','parrot_scheme_rust='+str(libs[0]),'-L','dependency='+str(work/'target/debug/deps'),'--out-dir',work]
        readonly='pub fn clear(lib: &parrot_scheme_rust::NativeLibrary) { lib.declarations().clear(); }'
        probe=work/'metadata.rs'
        probe.write_text('pub fn count(lib: &parrot_scheme_rust::NativeLibrary) -> usize { lib.declarations().count() }')
        run([*rustc,probe])
        probe.write_text(readonly)
        diagnostics=[m for line in run([*rustc,probe],negative=True).splitlines() if (m:=json.loads(line)).get('code')]
        assert len(diagnostics)==1 and diagnostics[0]['code']['code']=='E0599' and 'clear' in diagnostics[0]['message']
        lines=(candidate/FILE).read_text().splitlines()
        for method,(test,markers) in METHODS.items():
            assert 'test '+test+' ... ok' in tests
            row=next(r for r in inventory['methods'] if r['id']=='HostRegistryTest#'+method)
            first=next(i for i,s in enumerate(lines) if s.startswith('fn '+test+'('))
            end=next(i for i in range(first,len(lines)) if lines[i]=='}')
            for point,marker in zip(row['assertions'],markers,strict=True):
                evidence=dict(java=point,rust=test)
                if marker=='@readonly':
                    evidence.update(code=readonly,diagnostic='E0599')
                else:
                    needle=marker.removesuffix('@2')
                    positions=[i+1 for i in range(first,end) if needle in lines[i]]
                    evidence.update(file=str(FILE),line=positions[1 if marker.endswith('@2') else 0])
                out['mappings'].append(evidence)
        out['source_unchanged']=sources(candidate)==before and digests(frozen)==core and digests(host)==inventory['host_sources']
        out.update(success=out['source_unchanged'] and len(out['mappings'])==57, tests=24,
                   scope='重放 10 个 JVM 原方法，12 个 Rust 注册表场景、包外只读元数据正反例通过。57 个登记点含同一参数检查方法的 5 个既有点。')
    finally:
        with dest.open('x') as stream: json.dump(out,stream,ensure_ascii=True,indent=2)
    print({k:out[k] for k in ('success','scope')})
    return 0 if out['success'] else 1

if __name__=='__main__': raise SystemExit(main())
