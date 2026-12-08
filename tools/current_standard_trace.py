"""从选定的 JVM 完整快照，关联 R6RS 条款、原版 JUnit 原件及 Rust 迁移断言。"""
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

from jvm_cli_artifacts import review_receipt
from current_jvm import current_manifest, extract_current
from evidence_context import context
from run_update_regression import source_digests


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(root, migration_path, destination):
    selected = current_manifest()
    junit_path = review_receipt(root, selected, 'original')
    junit = json.loads(junit_path.read_bytes())
    migration = json.loads(migration_path.read_bytes())
    receipt = json.loads(migration_path.with_name('report.json').read_bytes())
    fixed = source_digests()
    if not (receipt['passed'] and receipt['source_sha256'] == sha(migration_path)
            and migration['success'] and migration['execution_complete'] and migration['all_java_assertions_passed']
            and migration['source_unchanged'] and migration['source_digests'] == fixed
            and migration['passed'] == migration['tests'] == len(migration['cases'])):
        raise ValueError('需要当前源码逐点通过并登记的完整迁移报告')
    methods = defaultdict(dict)
    for row in migration['cases']:
        method, ordinal = row['id'].rsplit('/', 1)
        if not row['rust_tests'] or row['status'] != '通过' or ordinal in methods[method]:
            raise ValueError('缺少通过的唯一迁移断言：' + row['id'])
        methods[method][ordinal] = row['rust_tests']
    with tempfile.TemporaryDirectory(dir=root / '.env') as temporary:
        stage = Path(temporary)
        source, manifest = extract_current(stage)
        identity = dict(base_commit=manifest['base_commit'], archive_sha256=manifest['archive_sha256'],
                        manifest_sha256=sha(selected))
        if not (junit['success'] and junit['source_unchanged'] and junit['working_snapshot'] == identity
                and junit['source_after'] == manifest['files'] and migration['revision'] == manifest['base_commit']
                and migration['archive_sha256'] == manifest['archive_sha256']):
            raise ValueError('JUnit 或 Rust 迁移报告与当前 JVM 快照不符')
        converted = stage / 'reports'
        converted.mkdir()
        executed = set()
        xml_files = {}
        for path in sorted((root / '.env/jvm-review' / junit_path.stem / 'reports').glob('TEST-*.xml')):
            xml_files[path.name] = sha(path)
            tree = ET.parse(path)
            for case in tree.getroot().findall('testcase'):
                method, separator, signature = case.attrib['name'].partition('(')
                key = case.attrib['classname'].rsplit('.', 1)[-1] + '#' + method
                if not (separator and method.isidentifier() and signature.endswith(')') and key not in executed
                        and all(case.find(tag) is None for tag in ('failure', 'error', 'skipped'))):
                    raise ValueError('JUnit 方法重复、未通过或身份无效：' + key)
                executed.add(key)
                case.set('name', method)
            tree.write(converted / path.name, encoding='utf-8')
        if sorted(executed) != sorted(junit['executed_methods']) or executed != set(junit['declared_methods']):
            raise ValueError('JUnit 原件与已登记的声明、执行清单不一致')
        raw = stage / 'standard.json'
        subprocess.run([sys.executable, source / 'tools/verify_r6rs_obligations.py', '--reports', converted,
                        '--output', raw], cwd=source, check=True)
        standard = json.loads(raw.read_bytes())
        if not standard['passed'] or standard['tests'] != len(executed):
            raise ValueError('当前 JVM 的标准验证未通过')
        obligations = {}
        reverse = defaultdict(set)
        for obligation, owners in standard['obligations'].items():
            keys = [class_name.rsplit('.', 1)[-1] + '#' + method for class_name, method in owners]
            if not keys or any(key not in executed or not methods.get(key) for key in keys):
                raise ValueError('标准条款缺少 JVM 方法或 Rust 通过记录：' + obligation)
            obligations[obligation] = keys
            for key in keys:
                for tests in methods[key].values():
                    for test in tests:
                        reverse[test].add(obligation)
        used = sorted({key for owners in obligations.values() for key in owners})
        if not used or current_manifest() != selected or sha(selected) != identity['manifest_sha256'] or fixed != source_digests():
            raise ValueError('标准追踪输入为空或在运行期间发生变化')
        result = dict(success=True, tests=len(obligations), upstream=manifest['upstream'], revision=manifest['base_commit'],
                      archive_sha256=manifest['archive_sha256'], source_unchanged=True, source_digests=fixed,
                      verification=standard, obligation_methods=obligations, method_assertions={k:methods[k] for k in used},
                      rust_obligations={k:sorted(v) for k,v in reverse.items()}, xml_sha256=xml_files,
                      junit_sha256=sha(junit_path), migration_sha256=sha(migration_path), execution=context())
        with destination.open('x') as stream:
            json.dump(result, stream, ensure_ascii=False, indent=2)
