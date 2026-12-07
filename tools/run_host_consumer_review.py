"""从工作区外使用公开 Rust API，复验 HostRegistry 的入参、结果与回调生存期。"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path

from evidence_context import context
from run_jvm_review import digests
from run_async_signature_review import sources
from host_sdk_consumer import configure_consumer, resolved_manifests

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'compat/host-registry-consumer'
TESTS = {
    'badArgumentTypesAndSizesAreRejectedBeforeChargingTheBudget': (
        'invalid_arguments_preserve_budget_and_never_enter_body',
        ['error.kind.code()', '.unwrap_err()', 'finish(&mut vm, expression)', 'remaining.load(', 'calls.load(']),
    'synchronousResultTypeAndValueCountAreChecked': (
        'synchronous_results_check_type_and_count',
        ['error.kind.code()', '.unwrap_err()', 'finish(&mut vm, "(read-value)")']),
    'aReturnedInvocationCannotRegisterWorkAfterItsContextWasSealed': (
        'returned_invocation_finishes_with_its_value',
        ['["1"]', 'finish(&mut machine(read)', '*saved.lock().unwrap() = Some(cx)']),
}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--batch', required=True)
    parser.add_argument('--candidate', type=Path, default=ROOT)
    args = parser.parse_args()
    project = args.candidate.resolve(strict=True)
    if project != ROOT and not project.is_relative_to(ROOT/'.env'):
        parser.error('候选必须位于远端隔离环境')
    if ROOT != (Path.home() / 'parrot/lang/scheme') or not re.fullmatch('[a-z0-9-]+', args.batch):
        parser.error('仅限远端隔离目录及新批次')
    dest = ROOT/'docs/evidence'/(args.batch+'.json')
    work = ROOT/'.env'/args.batch
    if dest.exists():
        parser.error('证据批次已存在')
    work.mkdir()
    parent = ROOT/'docs/progress/evidence/host-module-inventory-20261127-r02'
    inventory = json.loads((parent/'raw.json').read_bytes())
    receipt = json.loads((parent/'report.json').read_bytes())
    assert receipt['passed'] and digest(parent/'raw.json')==receipt['source_sha256']
    host = ROOT/'.runtime/upstream-jvm/host-api-20261127'
    frozen = ROOT/'.env/jvm-review/jvm-reader-dot-20261127-r01/sources'
    core = json.loads((ROOT/'docs/evidence/jvm-reader-dot-20261127-r01.json').read_bytes())['source_after']
    before = sources(project)
    inputs = [FIXTURES/'calls.rs', FIXTURES/'escaped_context.rs', Path(__file__)]
    files = {str(p.relative_to(ROOT)):digest(p) for p in inputs}
    assert digests(host)==inventory['host_sources'] and digests(frozen)==core
    out = dict(success=False,execution=context(),source_digests=before,inputs=files,steps=[],mappings=[])
    def run(cmd, cwd=work, negative=False):
        cp = subprocess.run(list(map(str,cmd)),cwd=cwd,capture_output=True,text=True,
                            env=dict(os.environ,CARGO_TARGET_DIR=str(work/'target')),timeout=600)
        out['steps'].append(dict(command=cp.args,exit_code=cp.returncode,stdout=cp.stdout,stderr=cp.stderr))
        if negative:
            assert cp.returncode!=0
        else:
            cp.check_returncode()
        return cp.stdout
    try:
        classes = work/'classes'
        classes.mkdir()
        prior = str(ROOT/'.env/host-module-inventory-20261127-r02/classes')
        javac = next(s['command'] for s in inventory['steps'] if s['command'][0]=='javac')
        run([str(classes) if x==prior else x for x in javac])
        cmd = next(s['command'] for s in inventory['steps'] if '--select-class' in s['command'])
        cmd = cmd[:cmd.index('--select-class')]
        idx = cmd.index('--class-path')+1
        paths = cmd[idx].split(':')
        assert paths[0]==prior
        cmd[idx]=':'.join([str(classes),*paths[1:]])
        for name in TESTS:
            cmd.extend(['--select-method','parrot.lang.scheme.platform.HostRegistryTest#'+name])
        run([*cmd,'--disable-ansi-colors','--details','summary','--reports-dir',work/'xml'])
        cases = [case for f in (work/'xml').glob('TEST-*.xml') for case in ET.parse(f).getroot().findall('testcase')]
        assert len(cases)==3 and {c.get('name').removesuffix('()') for c in cases}==set(TESTS)
        assert all(not any(c.find(t) is not None for t in ('failure','error','skipped')) for c in cases)
        (work/'src').mkdir()
        (work/'tests').mkdir()
        (work/'src/lib.rs').write_text('')
        shutil.copyfile(FIXTURES/'calls.rs',work/'tests/calls.rs')
        (work/'Cargo.toml').write_text('[workspace]\n[package]\nname="registry-consumer"\nversion="0.0.0"\nedition="2024"\n'
            '[features]\nstd=["parrot-scheme-rust/std"]\n[dependencies]\nparrot-scheme-rust={default-features=false,path='
            +json.dumps(str(project/'crates/scheme'))+'}\n')
        shutil.copyfile(project/'Cargo.lock',work/'Cargo.lock')
        expected = configure_consumer(project, work)
        run(['cargo','check','--offline'])
        metadata = json.loads(run(['cargo','metadata','--offline','--locked','--format-version','1']))
        out['resolved_manifests'] = resolved_manifests(metadata, expected)
        for features in ([],['--features','std']):
            tests = run(['cargo','test','--offline','--locked',*features,'--test','calls'])
            assert '3 passed; 0 failed; 0 ignored' in tests
            assert all(f'test {test} ... ok' in tests for test,_ in TESTS.values())
        shutil.copyfile(FIXTURES/'escaped_context.rs',work/'src/main.rs')
        result = run(['cargo','check','--offline','--locked','--features','std','--bin','registry-consumer','--message-format=json'],negative=True)
        diagnostics = [m['message'] for line in result.splitlines() if (m:=json.loads(line)).get('reason')=='compiler-message'
                       and m['message']['level']=='error' and m['message'].get('code')]
        assert diagnostics and all(d['code']['code']=='E0521' for d in diagnostics)
        assert all(any(s['is_primary'] and 'Some(cx)' in t['text'] for s in d['spans'] for t in s['text']) for d in diagnostics)
        lines = (FIXTURES/'calls.rs').read_text().splitlines()
        for name,(test,markers) in TESTS.items():
            row = next(r for r in inventory['methods'] if r['id']=='HostRegistryTest#'+name)
            first = next(i for i,s in enumerate(lines) if s.startswith('fn '+test+'('))
            last = next(i for i in range(first,len(lines)) if lines[i]=='}')
            for assertion,marker in zip(row['assertions'],markers,strict=True):
                file = 'calls.rs'
                if marker.startswith('*saved.'):
                    file = 'escaped_context.rs'
                    line = next(i for i,s in enumerate((FIXTURES/file).read_text().splitlines(),1) if marker in s)
                else:
                    line = next(i+1 for i in range(first,last) if marker in lines[i])
                out['mappings'].append(dict(java=assertion,rust_test=test if file=='calls.rs' else 'E0521',
                                            file=str((FIXTURES/file).relative_to(ROOT)),line=line))
        out['source_unchanged'] = before==sources(project) and all(digest(ROOT/k)==v for k,v in files.items()) and digests(host)==inventory['host_sources'] and digests(frozen)==core
        out.update(success=out['source_unchanged'] and len(out['mappings'])==11,tests=10,
                   scope='三个 JVM 原方法与 11 个登记点。工作区外 Rust 消费者 std/no_std 各三个运行场景通过，保存借用上下文在实际保存处触发 E0521。')
    finally:
        with dest.open('x') as stream:
            json.dump(out,stream,ensure_ascii=True,indent=2)
    print({k:out[k] for k in ('success','scope')})
    return 0 if out['success'] else 1

if __name__=='__main__':
    raise SystemExit(main())
