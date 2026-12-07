#!/usr/bin/env python3
"""核验上游assert独立补丁新增JUnit的AST登记点及已执行Rust映射。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--migration', required=True, type=Path)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    migration_path = (ROOT / args.migration).resolve()
    migration_path.relative_to(ROOT / 'docs/progress/evidence')
    migration = json.loads(migration_path.read_text())
    before = source_digests()
    if (not migration.get('all_java_assertions_passed') or not migration.get('source_unchanged')
            or before != migration.get('source_digests')):
        raise SystemExit('需要当前源码候选完整通过的固定迁移原件')
    manifest_path = ROOT / 'compat/jvm-assert-patch-tests.json'
    manifest = json.loads(manifest_path.read_text())
    patch_path = (ROOT / manifest['patch']).resolve()
    patch_path.relative_to(ROOT / 'patches/jvm')
    if digest(patch_path) != manifest['patch_sha256']:
        raise SystemExit('assert补丁摘要与增量映射不符')
    identities = [method['method'] for method in manifest['methods']]
    if len(set(identities)) != len(identities):
        raise SystemExit('增量映射包含重复方法')
    work = ROOT / '.env/assert-patch-catalog' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    reference = prepare(Path(manifest['patch']), work / 'sources')
    classes = work / 'catalog-classes'
    classes.mkdir()
    steps = []

    def run(command):
        result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=120)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if result.returncode:
            raise RuntimeError(result.stderr[-4000:])
        return result.stdout

    run(['javac', '-encoding', 'UTF-8', '-d', str(classes), str(ROOT / 'tools/JavaTestCatalog.java')])
    patched = json.loads(run(['java', '-cp', str(classes), 'JavaTestCatalog', reference['source_root']]))
    original = json.loads((ROOT / 'compat/java-tests.json').read_text())
    original_methods = {method['id']: method for method in original['methods']}
    patched_methods = {method['id']: method for method in patched['methods']}
    added = set(patched_methods) - set(original_methods)
    mapped = {method['method']: method for method in manifest['methods']}
    unchanged_original = (set(original_methods).issubset(patched_methods) and all(
        method['source'] == patched_methods[identity]['source']
        for identity, method in original_methods.items()))
    executed = set(re.findall(r'^test (\S+) \.\.\. ok$', migration['manual_stdout'], re.MULTILINE))
    rows = []
    for identity, mapping in mapped.items():
        method = patched_methods.get(identity, {})
        actual = [int(assertion['id'].rsplit('/', 1)[1]) for assertion in method.get('assertions', [])]
        rows.append({'method': identity, 'assertions': method.get('assertions', []),
                     'source': method.get('source'), 'rust_tests': mapping['rust_tests'],
                     'assessment': mapping['assessment'],
                     'passed': actual == mapping['assertions'] and bool(actual)
                     and all(test in executed for test in mapping['rust_tests'])
                     and len(mapping['assessment']) >= 100})
    unchanged = before == source_digests() and frozen_unchanged()
    checks = [
        {'name': '补丁摘要与映射固定来源一致',
         'passed': reference['patch_sha256'] == manifest['patch_sha256']},
        {'name': '仅新增映射中两个JUnit方法', 'passed': added == set(mapped) and len(added) == 2},
        {'name': '原1297方法正文保持一致', 'passed': unchanged_original},
        {'name': '十个AST登记点映射到已执行Rust场景', 'passed': all(row['passed'] for row in rows)
         and sum(len(row['assertions']) for row in rows) == 10},
        {'name': '完整迁移人工运行时退出零', 'passed': migration.get('manual_exit_code') == 0},
        {'name': '正式与冻结源码不变', 'passed': unchanged},
    ]
    report = {'schema_version': 1, 'success': all(row['passed'] for row in checks),
              'tests': len(checks), 'checks': checks, 'methods': rows,
              'additional_junit_methods': len(added),
              'additional_registration_points': sum(len(row['assertions']) for row in rows),
              'original_method_count': len(original_methods),
              'migration': str(migration_path.relative_to(ROOT)), 'migration_sha256': digest(migration_path),
              'manifest_sha256': digest(manifest_path), 'catalog_tool_sha256': digest(ROOT / 'tools/JavaTestCatalog.java'),
              'java_reference_patch': reference, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged, 'execution': context(),
              'scope': '独立补丁新增2个JUnit方法的10个AST登记点及完整循环语义人工映射，与固定完整迁移报告中真实执行的Rust测试交叉核验；不是新增10个独立用例，不改写原4236登记点，不取代修正版1299项JUnit执行。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in
                      ['success', 'tests', 'additional_junit_methods', 'additional_registration_points']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
