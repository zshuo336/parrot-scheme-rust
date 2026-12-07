"""用独立 Linux 环境中的 SDK 构建 Rust 长测，复用冻结 JVM 的事件验收条件。"""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib
import traceback


ROOT = (Path.home() / 'parrot/lang/scheme')
sys.path.insert(0, str(ROOT / 'tools'))
from evidence_context import context
from current_jvm import current_manifest
from jvm_cli_artifacts import current_cli
from event_contract import check_events


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def language_sources(root):
    paths = [root / 'Cargo.toml', root / 'Cargo.lock', root / '.cargo/scheme-dependencies.toml']
    for directory in ('crates', 'third_party', 'patches/numeric'):
        paths.extend((root / directory).rglob('*'))
    return {str(p.relative_to(root)): digest(p) for p in sorted(paths) if p.is_file()}


def patch_paths(root):
    manifest = tomllib.loads((root / 'Cargo.toml').read_text())
    result = {}
    for name, entry in manifest.get('patch', {}).get('crates-io', {}).items():
        path = (root / entry['path']).resolve(strict=True)
        path.relative_to(root)
        result[name] = path
    return result


def check_resolution(metadata, target, source, vendor, patches):
    expected = {**patches, 'parrot-scheme-rust': source / 'crates/scheme'}
    resolved = {}
    for pkg in metadata['packages']:
        path = Path(pkg['manifest_path']).resolve(strict=True)
        name = pkg['name']
        if name in expected:
            if name in resolved or pkg['source'] is not None or path != expected[name] / 'Cargo.toml':
                raise ValueError(f'离线依赖解析错误 {name}: {path}')
            resolved[name] = str(path)
        elif path != target / 'Cargo.toml' and not (path.is_relative_to(vendor) or path.is_relative_to(source)):
            raise ValueError(f'长测依赖来自隔离源码和 SDK 以外: {path}')
    if resolved.keys() != expected.keys():
        raise ValueError('缺少长测语言库或数值补丁依赖')
    return resolved


def check_sample_counts(events):
    for row in events:
        cycles = row['cycles']
        total = cycles + 100
        jobs = 5 * (4 + (cycles + 24) // 25)
        expected = dict(cancellations=total, resource_failures=total, async_retired=total,
                        executor_jobs=jobs, evaluations=18 * total + jobs)
        if cycles < 1 or any(type(row.get(k)) is not int or row[k] != n for k, n in expected.items()):
            raise ValueError(f'长测第 {cycles} 轮的事件计数不符')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--batch', required=True)
    parser.add_argument('--sdk-report', type=Path, required=True)
    parser.add_argument('--expected-manifest', type=Path, help='固定本次验收的语言源码清单')
    parser.add_argument('--reference', type=Path, help='复现旧批次时指定同时含负载与事件检查器的历史目录')
    parser.add_argument('--candidate', type=Path, help='仅在隔离预检时指定候选工作区')
    parser.add_argument('--seconds', type=int, required=True)
    parser.add_argument('--minimum-cycles', type=int, required=True)
    args = parser.parse_args()
    if (Path.cwd() != ROOT or not re.fullmatch(r'[a-z0-9-]{1,96}', args.batch)
            or not 1 <= args.seconds <= 7200 or args.minimum_cycles < 1):
        parser.error('远端目录、批次或负载参数无效')
    work = ROOT / '.env' / args.batch
    report = ROOT / 'docs/evidence' / (args.batch + '.json')
    assert not report.exists()
    sdk_report = json.loads(args.sdk_report.read_bytes())
    archive = ROOT / sdk_report['archive']
    candidate = args.candidate.resolve(strict=True) if args.candidate else None
    if candidate:
        candidate.relative_to(ROOT / '.env')
    identity = {}
    if args.reference:
        reference = args.reference.resolve(strict=True)
        java, = (reference / 'testkit/stress').rglob('LanguageSoak.java')
        checker = reference / 'tools/run_language_soak.py'
    else:
        manifest = current_manifest()
        upstream, receipt, jar, _ = current_cli(ROOT)
        shared = sdk_report['shared_examples']
        if (upstream['base_commit'] != shared['revision'] or upstream['archive_sha256'] != shared['archive_sha256']
                or digest(receipt) != shared['java_reference_sha256']):
            raise ValueError('SDK 和压力负载的 JVM 版本不同')
        name, = [p for p in upstream['files'] if p.startswith('testkit/stress/') and p.endswith('/LanguageSoak.java')]
        java = jar.parent / 'sources' / name
        if digest(java) != upstream['files'][name]:
            raise ValueError('压力负载与冻结快照不同')
        checker = Path(__file__).with_name('event_contract.py')
        identity = dict(upstream=upstream['upstream'], revision=upstream['base_commit'], java_path=name,
                        archive_sha256=upstream['archive_sha256'], manifest_sha256=digest(manifest),
                        reference_report_sha256=digest(receipt))
    sources = dict(driver=Path(__file__), rust=Path(__file__).with_name('src') / 'main.rs',
                   java=java, checker=checker, archive=archive, sdk_report=args.sdk_report)
    if args.expected_manifest:
        sources['expected_manifest'] = args.expected_manifest
    def snapshot():
        return {name: digest(path) for name, path in sources.items()}
    initial = snapshot()
    work.mkdir()
    result = dict(success=False, execution=context(), tests=0, sources=initial, jvm_reference=identity,
                  seconds=args.seconds, minimum_cycles=args.minimum_cycles, steps=[],
                  workspace=str(work.relative_to(ROOT)),
                  scope='隔离源码预检' if candidate else '原归档公开 SDK 下游验证')
    def run(name, cmd, timeout, cwd=work, env=None):
        with (work / (name+'.out')).open('x') as stdout, (work / (name+'.err')).open('x') as stderr:
            cp = subprocess.run(cmd, cwd=cwd, env=env, timeout=timeout, stdout=stdout, stderr=stderr)
        result['steps'].append(dict(name=name, command=list(map(str, cmd)), exit_code=cp.returncode))
        cp.check_returncode()
    try:
        assert sdk_report['success'] and initial['archive'] == sdk_report['archive_sha256']
        run('extract', ['tar', '-xzf', archive], 120)
        sdk = work / 'parrot-scheme-sdk'
        if language_sources(sdk) != sdk_report['source_digests']:
            raise ValueError('解包后的完整语言源码与 SDK 报告不同')
        source = candidate or sdk
        tested = language_sources(source)
        result['source_digests'] = tested
        if args.expected_manifest and tested != json.loads(args.expected_manifest.read_bytes()):
            raise ValueError('待验候选与指定的语言清单不同')
        dependency = source / 'crates/scheme'
        # 只编译独立下游工程，依赖和工具链都来自私有目录。
        target = work / 'consumer'
        (target / 'src').mkdir(parents=True)
        fixtures = target / 'fixtures'
        fixtures.mkdir()
        shutil.copyfile(sources['rust'], target / 'src/main.rs')
        fixture_digests = {}
        java_source = java.read_text()
        for name in ['LIBRARY', 'PROGRAM', 'EXPECTED', 'ALLOCATION', 'LOOP']:
            literals = r'"(?:[^"\\]|\\.)*"'
            rhs = re.search(r'private static final String '+name+r'\s*=\s*('+literals+
                            r'(?:\s*\+\s*'+literals+r')*)\s*;', java_source)
            if rhs is None:
                raise ValueError('无法读取冻结 Java 常量 '+name)
            (fixtures / name).write_text(''.join(json.loads(v) for v in re.findall(literals, rhs[1])))
            fixture_digests[name] = digest(fixtures / name)
        result['scheme_fixtures'] = fixture_digests
        (target / 'Cargo.toml').write_text(
            '[workspace]\n[package]\nname="language-soak"\nversion="0.0.0"\nedition="2024"\n'
            '[dependencies]\nparrot-scheme-rust={path='+json.dumps(str(dependency))+'}\n'
            'serde_json="=1.0.145"\n')
        (target / '.cargo').mkdir()
        config = target / '.cargo/config.toml'
        settings = '[source.crates-io]\nreplace-with="sdk"\n[source.sdk]\ndirectory="../parrot-scheme-sdk/vendor"\n'
        patches = patch_paths(source)
        if patches:
            settings += '[patch.crates-io]\n'
            for name, path in patches.items():
                settings += f'{json.dumps(name)} = {{ path = {json.dumps(str(path))} }}\n'
        config.write_text(settings)
        env = dict(os.environ, CARGO_HOME=str(work/'empty-cache'), CARGO_TARGET_DIR=str(work/'target'))
        run('lock', ['cargo','generate-lockfile','--offline'],60,target,env)
        run('metadata', ['cargo','metadata','--offline','--locked','--format-version','1'],120,target,env)
        result['resolved_manifests'] = check_resolution(
            json.loads((work / 'metadata.out').read_bytes()), target, source, sdk / 'vendor', patches)
        build_inputs = [config, target / 'Cargo.toml', target / 'Cargo.lock', target / 'src/main.rs',
                        *(fixtures / name for name in fixture_digests)]
        def build_snapshot():
            return {str(p.relative_to(target)): digest(p) for p in build_inputs}
        result['build_inputs'] = build_snapshot()
        run('build', ['cargo','build','--offline','--locked','--release'],420,target,env)
        binary = work/'target/release/language-soak'
        result['binary_sha256'] = digest(binary)
        run('events', [binary,str(args.seconds),str(args.minimum_cycles)],args.seconds+180,target,env)
        assert not (work/'events.err').stat().st_size
        events = [json.loads(line) for line in (work/'events.out').read_text().splitlines()]
        validate = check_events
        if args.reference:
            check = next(n for n in ast.parse(checker.read_text()).body
                         if isinstance(n, ast.FunctionDef) and n.name=='check_events')
            namespace = {}
            exec(compile(ast.Module(body=[check],type_ignores=[]),str(checker),'exec'),namespace)
            validate = namespace['check_events']
        result['result'] = validate(events,args.seconds,args.minimum_cycles)
        check_sample_counts(events)
        result['samples'] = len(events)-1
        result['unchanged'] = (initial == snapshot() and tested == language_sources(source)
                               and build_snapshot() == result['build_inputs']
                               and digest(binary) == result['binary_sha256'])
        if not result['unchanged']:
            raise ValueError('长测期间的源码、消费方输入或二进制摘要变化')
        result.update(success=True, tests=1)
    except Exception:
        result['error'] = traceback.format_exc()
    finally:
        result['logs'] = {p.name: digest(p) for p in sorted(work.iterdir()) if p.suffix in ('.err','.out')}
        with report.open('x') as stream:
            json.dump(result, stream, ensure_ascii=False, indent=2)
    print(report, result['success'], result.get('error',''), flush=True)
    return 0 if result['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
