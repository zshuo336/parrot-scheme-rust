#!/usr/bin/env python3
"""分开统计直接断言及保守辅助调用，审计全部原方法的迁移登记，不裁定人工映射语义。"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
JUNIT_NAMES = frozenset(('assertArrayEquals assertDoesNotThrow assertEquals assertFalse '
    'assertInstanceOf assertNotEquals assertNotNull assertNotSame assertNull assertSame '
    'assertThrows assertTimeoutPreemptively assertTrue').split())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('审计只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--migration', required=True, type=Path)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--semantic-reviews', type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧审计报告')
    migration_path = (ROOT / args.migration).resolve()
    migration_path.relative_to(ROOT / 'docs/progress/evidence')
    migration = json.loads(migration_path.read_text())
    catalog_path = ROOT / 'compat/java-tests.json'
    if migration['catalog_sha256'] != sha(catalog_path):
        raise SystemExit('目录与固定执行报告不对应')
    catalog = json.loads(catalog_path.read_text())
    generated = {case['id'] for case in catalog['cases']}
    cases = {case['id']: case for case in migration['cases']}
    seen, errors, methods = set(), [], []
    counts = Counter()
    reviewed = {}
    if args.semantic_reviews:
        review_path = (ROOT / args.semantic_reviews).resolve()
        review_path.relative_to(ROOT / 'compat')
        for review in json.loads(review_path.read_text())['reviews']:
            if not review.get('review', '').strip():
                raise SystemExit('人工复审必须记录逐场景比较依据')
            for number in review['assertions']:
                identity = review['method'] + '/' + str(number)
                if identity in reviewed:
                    raise SystemExit('人工复审重复登记: ' + identity)
                reviewed[identity] = review
    for method in catalog['methods']:
        links = []
        for assertion in method['assertions']:
            identity = assertion['id']
            if identity in seen:
                errors.append('重复登记: ' + identity)
            seen.add(identity)
            kind = ('直接JUnit断言名称调用' if assertion['operation'] in JUNIT_NAMES
                    else '辅助或保守同名调用')
            counts[kind] += 1
            case = cases.get(identity)
            if not case or case['status'] != '通过':
                errors.append('未真实通过: ' + identity)
            rust_tests = case.get('rust_tests', [case['rust_test']]) if case else []
            review = reviewed.get(identity)
            if review and (identity in generated or review['rust_test'] not in rust_tests):
                errors.append('人工复审与实际人工映射不对应: ' + identity)
            links.append({'id': identity, 'operation': assertion['operation'], 'category': kind,
                          'automatically_generated': identity in generated,
                          'rust_tests': rust_tests,
                          'semantic_review': review['review'] if review else '自动翻译规则或人工映射仍须按原输入和预期逐条复核',
                          'manual_semantic_reviewed': review is not None})
        if not links:
            errors.append('原方法无登记: ' + method['id'])
        methods.append({'id': method['id'], 'source_file': method['file'],
                        'line': method['line'], 'registrations': links})
    if set(cases) != seen:
        errors.append('执行报告与原方法登记集合不一致')
    if set(reviewed) - seen:
        errors.append('人工复审包含未知登记点')
    success = (not errors and migration['all_java_assertions_passed']
               and migration['execution_complete'] and migration['source_unchanged'])
    report = {'schema_version': 1, 'success': success, 'tests': len(methods),
              'test_files': len({method['source_file'] for method in methods}),
              'registered_points': len(seen), 'categories': dict(counts),
              'generated_points': len(generated), 'manual_points': len(seen - generated),
              'semantic_reviewed_manual_points': len(reviewed),
              'semantic_pending_manual_points': len(seen - generated - reviewed.keys()),
              'semantic_reviews_sha256': sha(review_path) if args.semantic_reviews else None,
              'catalog_sha256': sha(catalog_path), 'migration_sha256': sha(migration_path),
              'migration_report': str(migration_path.relative_to(ROOT)),
              'errors': errors, 'methods': methods, 'execution': context(),
              'scope': '1297个原测试方法的登记完整性与固定执行证据核对；直接断言按名称分类，辅助及保守同名调用保留但不冒充独立断言。此报告不证明人工映射语义等价。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'test_files',
        'registered_points', 'categories', 'generated_points', 'manual_points',
        'semantic_reviewed_manual_points', 'semantic_pending_manual_points', 'errors']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
