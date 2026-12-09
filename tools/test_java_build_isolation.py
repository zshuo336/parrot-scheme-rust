#!/usr/bin/env python3
"""同一冻结参考的并行构建必须隔离可写输入、class及报告。"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import types

ROOT = (Path.home() / 'parrot/lang/scheme')
if Path.cwd().resolve() != ROOT:
    raise SystemExit('仅允许指定远端')
sys.path.insert(0, str(ROOT / 'tools'))
from current_jvm import current_manifest, extract_current
from evidence_context import context
from run_update_regression import source_digests


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--candidate-overlay', type=Path)
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        raise SystemExit('拒绝覆盖报告')
    if args.candidate_overlay:
        implementation = (ROOT / args.candidate_overlay).resolve()
        implementation.relative_to(ROOT / '.runtime')
        module = types.ModuleType('isolated_compat_candidate')
        module.__file__ = str(ROOT / 'tools/compat.py')
        exec(compile(implementation.read_text(), str(implementation), 'exec'), module.__dict__)
    else:
        import compat as module
        implementation = ROOT / 'tools/compat.py'
    tested_sha = sha(implementation)
    before = source_digests()
    work = ROOT / '.env/java-build-isolation' / report.stem
    work.mkdir(parents=True, exist_ok=False)
    manifest = current_manifest()
    manifest_digest = sha(manifest)
    snapshot, source = extract_current(work)
    baseline = {
        'java_root': str(snapshot),
        'source_files': source['files'],
        'dependencies': json.loads((ROOT / 'compat/java-baseline.json').read_bytes())['dependencies'],
    }
    program = work / 'probe.ss'
    program.write_text('(+ 20 22)\n')
    checks, outputs, builds = [], [], []

    def check(name, passed):
        checks.append({'name': name, 'passed': bool(passed)})

    def probe(classpath):
        command = [str(ROOT / '.env/jdk/bin/java'), '-cp', classpath, 'JavaProbe', str(program)]
        result = subprocess.run(command, capture_output=True, text=True, timeout=30)
        try:
            observed = module.parse_probe(result.stdout) if result.returncode == 0 else None
        except (ValueError, IndexError):
            observed = None
        return {'exit_code': result.returncode, 'observed': observed, 'stderr': result.stderr,
                'passed': observed == {'output': '', 'values': ['42'], 'error': None, 'exit_status': None}}

    try:
        first = module.build_java(snapshot, baseline, ROOT / '.env/jdk', work / 'runtime', manifest)
        classes_one = Path(first[0].split(os.pathsep)[0])
        initial = {str(path.relative_to(classes_one)): sha(path)
                   for path in classes_one.rglob('*') if path.is_file()}
        with ThreadPoolExecutor(max_workers=6) as pool:
            second_future = pool.submit(module.build_java, None, baseline, ROOT / '.env/jdk', work / 'runtime', manifest)
            during = list(pool.map(lambda _: probe(first[0]), range(12)))
            second = second_future.result()
            afterwards = list(pool.map(lambda _: probe(second[0]), range(12)))
        outputs.extend(during + afterwards)
        builds = [first[1], second[1]]
        classes_two = Path(second[0].split(os.pathsep)[0])
        check('并行构建的class目录独立', classes_one.resolve() != classes_two.resolve())
        check('并行构建的源码副本独立', first[2].resolve() != second[2].resolve())
        check('并行构建的依赖副本独立', not set(first[0].split(os.pathsep)[1:]) & set(second[0].split(os.pathsep)[1:]))
        check('编译期间首构建十二次加载成功', len(during) == 12 and all(item['passed'] for item in during))
        check('次构建十二次加载成功', len(afterwards) == 12 and all(item['passed'] for item in afterwards))
        check('旧class在后续编译后逐字节不变', initial == {str(path.relative_to(classes_one)): sha(path)
              for path in classes_one.rglob('*') if path.is_file()})
        check('每次构建的class摘要均匹配实体', all(build[1]['classes'] == {
              str(path.relative_to(Path(build[0].split(os.pathsep)[0]))): sha(path)
              for path in Path(build[0].split(os.pathsep)[0]).rglob('*') if path.is_file()} for build in [first, second]))
        check('每次构建都有独立完整报告', all((path.parent / 'build.json').is_file()
              and json.loads((path.parent / 'build.json').read_text()) == build
              for path, build in [(classes_one, first[1]), (classes_two, second[1])]))
        check('同一来源独立编译产物一致', first[1]['classes'] == second[1]['classes'])
        publication = work / 'atomic.json'
        module.write_json(publication, {'index': -1, 'payload': 'seed'})
        stop = threading.Event()
        reading = threading.Event()
        read_errors, reads = [], [0]

        def observe():
            while not stop.is_set():
                try:
                    value = json.loads(publication.read_text())
                    if not isinstance(value.get('index'), int) or not isinstance(value.get('payload'), str):
                        read_errors.append('不完整对象')
                    reads[0] += 1
                    reading.set()
                except (OSError, ValueError) as error:
                    read_errors.append(str(error))
                    reading.set()

        thread = threading.Thread(target=observe)
        thread.start()
        try:
            if not reading.wait(5):
                raise RuntimeError('报告读取线程未启动')
            with ThreadPoolExecutor(max_workers=4) as pool:
                list(pool.map(lambda index: module.write_json(publication, {'index': index, 'payload': 'x' * 32768}), range(64)))
        finally:
            stop.set()
            thread.join(5)
        check('并发报告发布无半写JSON', reads[0] > 0 and not read_errors and not thread.is_alive())
        outputs.append({'json_reads': reads[0], 'json_errors': read_errors[:16], 'atomic_writes': 64})
    except Exception as error:
        checks.append({'name': '验收过程异常', 'passed': False, 'error': repr(error)})
    check('当前 JVM 源码、归档与清单始终一致',
          sha(current_manifest()) == manifest_digest and
          sha(manifest.with_name('input.tar')) == source['archive_sha256'] and
          source['files'] == {str(path.relative_to(snapshot)): sha(path)
                              for path in snapshot.rglob('*') if path.is_file()})
    unchanged = before == source_digests() and tested_sha == sha(implementation)
    check('候选和父来源未改', unchanged)
    success = len(checks) == 12 and all(item['passed'] for item in checks)
    data = {'schema_version': 1, 'success': success, 'tests': len(checks), 'checks': checks,
            'outputs': outputs, 'builds': builds, 'source_digests': before, 'source_unchanged': unchanged,
            'implementation': str(implementation.relative_to(ROOT)), 'implementation_sha256': tested_sha,
            'driver_sha256': sha(Path(__file__)), 'execution': context(),
            'jvm_reference': {'upstream': source['upstream'], 'revision': source['base_commit'],
                              'archive_sha256': source['archive_sha256'], 'manifest_sha256': manifest_digest},
            'scope': '同一冻结JVM参考同时构建两份独立源码、依赖和class目录；另一构建进行时首参考十二次加载，加次参考十二次加载；逐文件不变性与独立报告，64次并发JSON发布。十二是工程合同数，不是十二种语言行为，不自动关闭语言或硬件任务。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({'success': success, 'checks': checks}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
