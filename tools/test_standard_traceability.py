#!/usr/bin/env python3
"""远端核对声明复审门禁拒绝假引用、候选漂移与越界路径。"""
import argparse
from copy import deepcopy
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import build_standard_traceability as trace
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


class ExecutionReferenceTests(unittest.TestCase):
    def test_stage_namespaces_match_migration_identifiers(self):
        migration = {
            'manual_exit_code': 0, 'manual_stdout': 'test runtime::one ... ok\n',
            'unit_exit_code': 0, 'unit_stdout': 'test numeric::two ... ok\n',
            'cli_exit_code': 0, 'cli_stdout': 'test packaged::three ... ok\n',
        }
        self.assertEqual(trace.executed_extra_tests(migration), {
            'runtime::one', 'unit::numeric::two', 'cli::packaged::three'})

    def test_failed_and_ignored_cases_never_become_passed_references(self):
        migration = {'unit_exit_code': 0, 'unit_stdout': (
            'test passed ... ok\ntest failed ... FAILED\ntest omitted ... ignored\n'
            'untrusted test forged ... ok\n')}
        self.assertEqual(trace.executed_extra_tests(migration), {'unit::passed'})

    def test_nonzero_or_absent_stage_cannot_supply_references(self):
        for status in [1, 124, None]:
            with self.subTest(status=status):
                self.assertEqual(trace.executed_extra_tests({
                    'unit_exit_code': status, 'unit_stdout': 'test stale ... ok\n'}), set())
        self.assertEqual(trace.executed_extra_tests({}), set())


class DeclarationReviewTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'crates/scheme/src/evaluation.rs'
        self.source.parent.mkdir(parents=True)
        self.source.write_text('fn evaluate() {}\n')
        self.digests = {'crates/scheme/src/evaluation.rs': trace.sha(self.source)}
        self.entry = {
            'id': 'eval', 'signature': '(eval expression environment) procedure',
            'assessment': '逐项核对指定环境、编译错误责任、导入变量只读、同VM异常和多值传播。' * 4,
            'positive_tests': ['success'], 'negative_tests': ['reject'],
            'rust_sources': ['evaluation.rs'],
        }
        self.declaration = {'signature': self.entry['signature']}
        self.patch = patch.object(trace, 'ROOT', self.root)
        self.patch.start()
        self.addCleanup(self.patch.stop)

    def validate(self):
        return trace.validate_declaration_review(
            self.entry, self.declaration, {'success', 'reject'}, self.digests)

    def test_accepts_only_current_sources_and_passed_polarities(self):
        before = deepcopy(self.entry)
        record, errors = self.validate()
        self.assertEqual(errors, [])
        self.assertEqual(record['source_digests'], {'evaluation.rs': trace.sha(self.source)})
        self.assertEqual(self.entry, before)

    def test_rejects_frozen_signature_mismatch(self):
        self.entry['signature'] = '(eval expression) procedure'
        self.assertTrue(self.validate()[1])

    def test_rejects_unexecuted_positive_example(self):
        self.entry['positive_tests'] = ['unknown']
        self.assertTrue(self.validate()[1])

    def test_rejects_unexecuted_negative_example(self):
        self.entry['negative_tests'] = ['unknown']
        self.assertTrue(self.validate()[1])

    def test_requires_both_example_polarities(self):
        for polarity in ['positive_tests', 'negative_tests']:
            with self.subTest(polarity=polarity):
                saved = self.entry[polarity]
                self.entry[polarity] = []
                self.assertTrue(self.validate()[1])
                self.entry[polarity] = saved

    def test_rejects_changed_implementation(self):
        self.source.write_text('fn changed() {}\n')
        self.assertTrue(self.validate()[1])

    def test_rejects_missing_or_escaping_implementation(self):
        for name in ['missing.rs', '../../../outside.rs', str(self.root / 'outside.rs')]:
            with self.subTest(name=name):
                self.entry['rust_sources'] = [name]
                self.assertTrue(self.validate()[1])

    def test_requires_implementation_and_semantic_explanation(self):
        for key, value in [('rust_sources', []), ('assessment', '通过')]:
            with self.subTest(key=key):
                saved = self.entry[key]
                self.entry[key] = value
                self.assertTrue(self.validate()[1])
                self.entry[key] = saved


class FindingReviewTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'crates/scheme/src/compiler.rs'
        self.source.parent.mkdir(parents=True)
        self.source.write_text('fn compile() {}\n')
        self.digests = {'crates/scheme/src/compiler.rs': trace.sha(self.source)}
        self.entry = {
            'id': 'assert', 'bundle': 'core', 'obligation': 'ASSERT',
            'declaration_ids': ['assert-syntax'], 'rust_sources': ['compiler.rs'],
            'assessment': '规范要求assert只求值一次并返回原真值，保留原冻结失败及独立修复复验。' * 4,
            'evidence': 'failed', 'resolution_evidence': 'fixed',
        }
        self.write_evidence('failed', False)
        self.write_evidence('fixed', True)
        self.patch = patch.object(trace, 'ROOT', self.root)
        self.patch.start()
        self.addCleanup(self.patch.stop)

    def write_evidence(self, identity, passed, **changes):
        folder = self.root / 'docs/progress/evidence' / identity
        folder.mkdir(parents=True, exist_ok=True)
        raw = {'success': passed, 'source_unchanged': True, 'source_digests': self.digests, **changes}
        (folder / 'raw.json').write_text(json.dumps(raw))
        (folder / 'report.json').write_text(json.dumps({
            'passed': passed, 'raw_report': 'raw.json', 'source_sha256': trace.sha(folder / 'raw.json')}))

    def validate(self):
        return trace.validate_findings([self.entry], {('core', 'ASSERT')}, {'assert-syntax'}, self.digests)

    def test_preserves_failure_and_records_current_success(self):
        records, errors = self.validate()
        self.assertEqual(errors, [])
        self.assertEqual(records[0]['status'], '已修复并专项复验')

    def test_unresolved_findings_remain_explicitly_open(self):
        del self.entry['resolution_evidence']
        records, errors = self.validate()
        self.assertEqual(errors, [])
        self.assertEqual(records[0]['status'], '待修复或复验')

    def test_rejects_forged_failed_evidence_and_failed_resolution(self):
        self.write_evidence('failed', True)
        self.assertTrue(self.validate()[1])
        self.write_evidence('failed', False)
        self.write_evidence('fixed', False)
        self.assertTrue(self.validate()[1])

    def test_rejects_tampering_and_candidate_drift(self):
        raw = self.root / 'docs/progress/evidence/fixed/raw.json'
        raw.write_text('{}')
        self.assertTrue(self.validate()[1])
        self.write_evidence('fixed', True, source_digests={'crates/scheme/src/compiler.rs': 'other'})
        self.assertTrue(self.validate()[1])
        self.write_evidence('fixed', True, source_digests={})
        self.assertTrue(self.validate()[1])

    def test_rejects_invalid_or_duplicate_scope(self):
        for field, value in [('bundle', 'unknown'), ('declaration_ids', ['missing']),
                             ('evidence', '..'), ('rust_sources', ['../../../outside'])]:
            with self.subTest(field=field):
                saved = self.entry[field]
                self.entry[field] = value
                self.assertTrue(self.validate()[1])
                self.entry[field] = saved
        self.assertTrue(trace.validate_findings(
            [self.entry, self.entry], {('core', 'ASSERT')}, {'assert-syntax'}, self.digests)[1])


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    stream = io.StringIO()
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(test)
                               for test in [ExecutionReferenceTests, DeclarationReviewTests, FindingReviewTests])
    result = unittest.TextTestRunner(stream=stream, verbosity=2).run(suite)
    report = {
        'schema_version': 1, 'success': result.wasSuccessful(),
        'tests': result.testsRun, 'failures': len(result.failures), 'errors': len(result.errors),
        'stdout': stream.getvalue(), 'execution': context(),
        'tool_sha256': hashlib.sha256((ROOT / 'tools/build_standard_traceability.py').read_bytes()).hexdigest(),
        'scope': '声明签名、已通过正反例、实现摘要及路径边界；新增缺陷失败原件、修复证据、候选摘要和未解决状态门禁。不代表完整标准符合性。',
    }
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(stream.getvalue(), end='')
    return 0 if result.wasSuccessful() else 1


if __name__ == '__main__':
    raise SystemExit(main())
