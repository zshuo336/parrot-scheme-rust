"""在独立环境清点上游 host-api 的原方法，并运行已审查的通用宿主测试。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from evidence_context import context
from run_jvm_review import digests

ROOT = Path(__file__).resolve().parents[1]
CLASSES = {
    'HostFunctionSpecTest', 'HostBindingsRetirementTest', 'HostMetadataTest',
    'HostRegistryTest', 'HostRegistryExecutorTest', 'ManagedHostExecutionTest', 'CommandAuthorityTest',
}


def run(reference, host, output, report):
    java = ROOT / 'tools/JavaTestCatalog.java'
    root = output / 'source'
    root.mkdir()
    (root / 'core').symlink_to(reference / 'core')
    (root / 'cli').symlink_to(reference / 'cli')
    (root / 'host-api').symlink_to(host)
    jars = [*sorted((ROOT / '.runtime/upstream-dependencies').rglob('*.jar')),
            ROOT / '.env/downloads/gson-2.10.1.jar']
    junit = ROOT / '.env/downloads/junit-platform-console-standalone-1.8.2.jar'
    compiled = output / 'classes'
    compiled.mkdir()

    def invoke(command, *, stdout_path=None):
        args = list(map(str, command))
        result = subprocess.run(args, capture_output=True, timeout=600)
        if stdout_path:
            stdout_path.write_bytes(result.stdout)
        report['steps'].append(dict(command=args, exit_code=result.returncode,
                                    stdout=str(stdout_path) if stdout_path else result.stdout.decode(),
                                    stderr=result.stderr.decode()))
        result.check_returncode()

    catalog = output / 'host-catalog.json'
    invoke(['java', java, root, 'host-api'], stdout_path=catalog)
    methods = json.loads(catalog.read_bytes())['methods']
    expected = set()
    rows = []
    for method in methods:
        selected = method['id'].split('#')[0] in CLASSES
        if selected:
            expected.add(method['id'])
        rows.append(dict(id=method['id'], file=method['file'], line=method['line'],
                         assertions=method['assertions'],
                         scope='通用宿主' if selected else '待逐方法复核',
                         rust_status='待映射' if selected else '待裁定'))
    report.update(methods=rows, catalog_sha256=hashlib.sha256(catalog.read_bytes()).hexdigest())
    cp = ':'.join(map(str, [junit, *jars]))
    sources = [*sorted((reference / 'core/src/main/java').rglob('*.java')),
               *sorted((host / 'src/main/java').rglob('*.java')),
               *sorted((host / 'src/test/java').rglob('*.java'))]
    invoke(['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', cp, '-d', compiled, *sources])
    run_cp = ':'.join(map(str, [compiled, reference / 'core/src/main/resources', *jars]))
    selectors = [arg for name in sorted(CLASSES)
                 for arg in ('--select-class', 'parrot.lang.scheme.platform.' + name)]
    invoke(['java', '-Xmx768m', '-jar', junit, '--class-path', run_cp, *selectors,
            '--disable-ansi-colors', '--details', 'summary', '--reports-dir', output / 'xml'])
    executed = []
    for xml in sorted((output / 'xml').glob('TEST-*.xml')):
        for case in ET.parse(xml).getroot().findall('testcase'):
            key = case.attrib['classname'].rsplit('.', 1)[-1] + '#' + case.attrib['name'].removesuffix('()')
            if any(case.find(tag) is not None for tag in ('failure', 'error', 'skipped')):
                raise ValueError('JUnit 未通过 ' + key)
            executed.append(key)
    if not expected or set(executed) != expected or len(executed) != len(expected):
        raise ValueError('JUnit XML 与 AST 方法集合不一致')
    report.update(executed=sorted(executed), tests=len(executed),
                  test_files=len({row['file'] for row in rows}), all_methods=len(rows),
                  selected_assertions=sum(len(row['assertions']) for row in rows if row['id'] in expected))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--batch', required=True)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or not args.batch.replace('-', '').isalnum():
        raise SystemExit('需要指定远端和独立批次')
    host = ROOT / '.runtime/upstream-jvm/host-api-20261127'
    parent = ROOT / 'docs/evidence/jvm-reader-dot-20261127-r01.json'
    reference = ROOT / '.env/jvm-review' / parent.stem / 'sources'
    target = ROOT / 'docs/evidence' / (args.batch + '.json')
    output = ROOT / '.env' / args.batch
    output.mkdir(exist_ok=False)
    expected = json.loads(parent.read_bytes())
    report = dict(success=False, steps=[], execution=context(), host_sources=digests(host),
                  parent_junit_sha256=hashlib.sha256(parent.read_bytes()).hexdigest(),
                  scope='按方法清点 host-api，选定的通用宿主原测试独立运行。Rust 迁移另行验收。')
    before = digests(reference)
    try:
        if not expected['success'] or expected['source_after'] != before:
            raise ValueError('JVM 参考文件与已通过的原始报告不一致')
        run(reference, host, output, report)
        report['source_unchanged'] = digests(host) == report['host_sources'] and digests(reference) == before
        report['success'] = report['source_unchanged']
    finally:
        with target.open('x') as stream:
            json.dump(report, stream, ensure_ascii=True, indent=2)
        print({key: report.get(key) for key in (
            'test_files', 'all_methods', 'tests', 'selected_assertions', 'success')}, flush=True)
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
