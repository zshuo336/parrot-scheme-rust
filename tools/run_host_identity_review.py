"""重放旧版 host-api 的宿主身份合同。当前 JVM 的宿主验收使用 run_sdk_host_suite.py。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

from evidence_context import context
from run_jvm_review import digests
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cases():
    rows = []
    for field in ('task', 'attempt', 'trace'):
        for char, count, accepted in (
                ('A', 0, False), ('A', 1, True), ('A', 512, True), ('A', 513, False),
                ('界', 512, True), ('界', 513, False), ('😀', 256, True), ('😀', 257, False),
                ('\0', 1, False), ('\n', 1, False), ('\u007f', 1, False), ('\u0080', 1, False),
                ('\u009f', 1, False), ('\u00a0', 1, True), ('\u200d', 1, True)):
            rows.append((f'{field}-{ord(char):x}-{count}', field, ord(char), count, 0, accepted))
    for epoch, accepted in ((-1, False), (0, True), (2**63-1, True), (2**63, False)):
        rows.append((f'epoch-{epoch}', 'task', ord('x'), 1, epoch, accepted))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现包含 UiLeaseCoordinator 的历史 JVM 归档')
    parser.add_argument('--junit', required=True, type=Path)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or Path.cwd() != ROOT:
        parser.error('只允许在指定远端运行')
    for path in (args.report, args.junit):
        path.resolve().relative_to(ROOT/'docs/evidence')
    work = ROOT/'.env'/args.report.stem
    work.mkdir()
    original = json.loads(args.junit.read_bytes())
    src = ROOT/'.env/jvm-review'/args.junit.stem/'sources'
    dependencies = json.loads((ROOT/'compat/java-baseline.json').read_bytes())['dependencies']
    if not (original['success'] and original['source_unchanged'] and original['upstream_archive'] and
            digests(src) == original['source_after'] and
            all(digest(ROOT/name) == value for name, value in dependencies.items())):
        raise ValueError('JVM 原版来源或依赖摘要不一致')
    rust = source_digests()
    probes = [ROOT/'tools'/name for name in ('HostIdentityProbe.java', 'HostIdentityProbe.rs')]
    out = dict(success=False, execution=context(), junit_sha256=digest(args.junit), source_digests=rust,
               harness={p.name:digest(p) for p in [*probes, Path(__file__)]}, steps=[], cases=[])
    rows = cases()
    wire = ''.join(f'{key}\t{field}\t{scalar:x}\t{count}\t{epoch}\n'
                   for key, field, scalar, count, epoch, _ in rows)
    expected = {key:str(accepted).lower() for key, *_, accepted in rows}
    assert len(expected) == len(rows)

    def run(command, *, data='', cwd=work):
        cp = subprocess.run(list(map(str,command)), input=data, text=True, capture_output=True, cwd=cwd,
                            env=dict(os.environ, CARGO_TARGET_DIR=str(work/'target')), timeout=600)
        out['steps'].append(dict(command=cp.args, exit_code=cp.returncode, stdout=cp.stdout, stderr=cp.stderr))
        cp.check_returncode()
        return cp.stdout

    try:
        classes = work/'classes'
        classes.mkdir()
        cp = os.pathsep.join(str(ROOT/name) for name in dependencies)
        java_sources = [f for module in ('core', 'host-api') for f in sorted((src/module/'src/main/java').rglob('*.java'))]
        run(['javac','--release','11','-encoding','UTF-8','-cp',cp,'-d',classes,*java_sources,probes[0]])
        java = run(['java','-cp',str(classes)+os.pathsep+cp,'HostIdentityProbe'],data=wire)
        (work/'src').mkdir()
        shutil.copyfile(probes[1],work/'src/main.rs')
        shutil.copyfile(ROOT/'Cargo.lock',work/'Cargo.lock')
        (work/'Cargo.toml').write_text('[workspace]\n[package]\nname="host-identity-probe"\nversion="0.0.0"\n'
                'edition="2024"\n[dependencies]\nparrot-scheme-rust={path='+json.dumps(str(ROOT/'crates/scheme'))+'}\n')
        run(['cargo','build','--offline'])
        actual = run([work/'target/debug/host-identity-probe'],data=wire)
        for label, output in (('java',java), ('rust',actual)):
            lines = [line.split('\t') for line in output.splitlines()]
            if len(lines) != len(expected) or dict(lines).keys() != expected.keys():
                raise ValueError(label+' 的输出有缺项、重复或额外项')
        j, r = (dict(line.split('\t') for line in output.splitlines()) for output in (java,actual))
        out['cases'] = [dict(id=k, expected=v, java=j[k], rust=r[k], passed=j[k]==r[k]==v) for k,v in expected.items()]
        out['source_unchanged'] = source_digests()==rust and digests(src)==original['source_after']
        out['tests'] = len(rows)
        out['success'] = all(row['passed'] for row in out['cases']) and out['source_unchanged']
        out['scope'] = '三个标识符的 UTF-16 长度、空串和控制字符，及执行代数的公共取值域。越过语言整数类型的输入在各自文本转换阶段或构造时拒绝。'
    finally:
        with args.report.open('x') as stream:
            json.dump(out,stream,ensure_ascii=False,indent=2)
    print({k:out[k] for k in ('success','tests','source_unchanged')})
    return 0 if out['success'] else 1


if __name__=='__main__':
    raise SystemExit(main())
