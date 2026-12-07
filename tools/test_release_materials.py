#!/usr/bin/env python3
"""验证发布验收不会混用旧候选、改变后的许可正文或失效清单。"""
import argparse
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from evidence_context import context
import run_release_install_review as review


class MaterialsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='scheme-release-materials-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.materials = self.root / 'docs/licenses/candidate'
        self.materials.mkdir(parents=True)
        self.receipt = self.root / 'docs/progress/evidence/candidate/raw.json'
        self.receipt.parent.mkdir(parents=True)
        (self.root / 'Cargo.lock').write_text('candidate-lock')
        self.inventory = {'cargo_lock_sha256': review.sha(self.root / 'Cargo.lock'),
                          'packages': [{'name': 'language', 'issues': []}]}
        (self.materials / 'inventory.json').write_text(json.dumps(self.inventory))
        (self.materials / 'sbom.spdx.json').write_text('{}')
        (self.materials / 'NOTICE').write_text('original-notice')
        self.sources = {'Cargo.lock': review.sha(self.root / 'Cargo.lock')}
        self.report = {'success': True, 'source_unchanged': True, 'manifest': 'Cargo.toml',
                       'source_digests': self.sources.copy(), 'input_digests': self.sources.copy(),
                       'output_directory': 'docs/licenses/candidate', 'package_count': 1,
                       'packages_with_notices': 1}
        self.write_receipt()
        scope = patch.object(review, 'ROOT', self.root)
        scope.start()
        self.addCleanup(scope.stop)

    def write_receipt(self):
        self.report['artifacts'] = {str(p.relative_to(self.root)): review.sha(p)
                                    for p in self.materials.rglob('*') if p.is_file()}
        self.receipt.write_text(json.dumps(self.report))

    def accept(self):
        return review.license_materials(self.receipt, self.sources)

    def test_same_candidate_uses_exact_materials(self):
        directory, receipt = self.accept()
        self.assertEqual(directory, self.materials)
        self.assertEqual(receipt['packages'], 1)
        self.assertEqual(receipt['sha256'], review.sha(self.receipt))
        self.assertEqual(receipt['artifacts'], self.report['artifacts'])

    def test_old_source_receipt_is_rejected(self):
        old_sources = copy.deepcopy(self.sources)
        old_sources['Cargo.lock'] = '0' * 64
        with self.assertRaisesRegex(AssertionError, '当前源码候选'):
            review.license_materials(self.receipt, old_sources)

    def test_failed_receipt_cannot_package(self):
        for field in ['success', 'source_unchanged']:
            with self.subTest(field=field):
                self.report[field] = False
                self.write_receipt()
                with self.assertRaisesRegex(AssertionError, '许可报告未通过'):
                    self.accept()
                self.report[field] = True

    def test_changed_notice_is_rejected(self):
        (self.materials / 'NOTICE').write_text('changed-notice')
        with self.assertRaisesRegex(AssertionError, '摘要'):
            self.accept()

    def test_extra_unreviewed_file_is_rejected(self):
        (self.materials / 'extra').write_text('unreviewed')
        with self.assertRaisesRegex(AssertionError, '文件集合'):
            self.accept()

    def test_missing_original_material_is_rejected(self):
        (self.materials / 'NOTICE').unlink()
        with self.assertRaisesRegex(AssertionError, '文件集合'):
            self.accept()

    def test_mismatched_lock_in_inventory_is_rejected(self):
        self.inventory['cargo_lock_sha256'] = '0' * 64
        (self.materials / 'inventory.json').write_text(json.dumps(self.inventory))
        self.write_receipt()
        with self.assertRaisesRegex(AssertionError, '锁文件'):
            self.accept()

    def test_missing_package_notices_are_rejected(self):
        self.report['packages_with_notices'] = 0
        self.write_receipt()
        with self.assertRaisesRegex(AssertionError, '包数'):
            self.accept()

    def test_symlink_material_is_rejected(self):
        (self.materials / 'linked').symlink_to(self.materials / 'NOTICE')
        with self.assertRaisesRegex(AssertionError, '包含链接'):
            self.accept()


class BuildBindingTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='scheme-release-binding-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        scope = patch.object(review, 'ROOT', self.root)
        scope.start()
        self.addCleanup(scope.stop)
        self.sources = {'Cargo.toml': 'frozen'}
        self.receipt = self.root / 'docs/progress/evidence/build-01/raw.json'
        self.receipt.parent.mkdir(parents=True)
        self.checkpoint = self.root / 'docs/progress/checkpoints/save-01'
        (self.checkpoint / 'docs').mkdir(parents=True)
        self.paths = []
        builds, probes = [], []
        for label in ('a', 'b'):
            target = self.root / '.env/reproducible/test' / label
            binary = target / 'release/parrot-scheme-rust'
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b'identical-cli')
            self.paths.append(binary)
            builds.append({'command': ['cargo', 'build', '--target-dir', str(target)], 'exit_code': 0})
            probes.append({'command': [str(binary), '-e', '(+ 40 2)'], 'exit_code': 0,
                           'stdout': '42\n', 'stderr': ''})
        report = {'success': True, 'source_unchanged': True, 'source_digests': self.sources,
                  'steps': builds + probes, 'comparisons': [{'artifact': 'parrot-scheme-rust',
                  'passed': True, 'sha256': [review.sha(p) for p in self.paths]}]}
        self.receipt.write_text(json.dumps(report))
        index = self.receipt.with_name('report.json')
        index.write_text(json.dumps({'passed': True, 'source_sha256': review.sha(self.receipt)}))
        files = {}
        for name in ('docs/TASKS.md', 'docs/EXECUTION-PLAN.md'):
            (self.checkpoint / name).write_text(name)
            files[name] = review.sha(self.checkpoint / name)
        manifest = {'files': files, 'evidence': [{'id': self.receipt.parent.name,
                    'passed': True, 'report_sha256': review.sha(index)}]}
        (self.checkpoint / 'manifest.json').write_text(json.dumps(manifest))

    def accept(self):
        return review.verified_build_inputs(self.receipt, self.checkpoint, self.sources)

    def test_two_independent_verified_binaries(self):
        binaries, binding = self.accept()
        self.assertEqual(binaries, self.paths)
        self.assertEqual(binding['cli_sha256'], review.sha(self.paths[0]))

    def test_changed_second_cli(self):
        self.paths[1].write_bytes(b'different')
        with self.assertRaisesRegex(AssertionError, '磁盘上的 CLI'):
            self.accept()

    def test_repeated_binary_is_not_two_builds(self):
        self.paths[1].unlink()
        self.paths[1].hardlink_to(self.paths[0])
        with self.assertRaisesRegex(AssertionError, '独立文件'):
            self.accept()

    def test_changed_checkpoint_plan(self):
        (self.checkpoint / 'docs/EXECUTION-PLAN.md').write_text('later plan')
        with self.assertRaisesRegex(AssertionError, '保存点的任务或计划'):
            self.accept()

    def test_old_source_build(self):
        self.sources['Cargo.toml'] = 'new candidate'
        with self.assertRaisesRegex(AssertionError, '当前源码候选'):
            self.accept()


def main():
    root = Path(__file__).resolve().parents[1]
    if root != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    report = (root / args.report).resolve()
    report.relative_to(root / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    tools = {str(p.relative_to(root)): review.sha(p) for p in
             [Path(__file__), root / 'tools/run_release_install_review.py']}
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(group)
                               for group in (MaterialsTests, BuildBindingTests))
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    unchanged = all(review.sha(root / p) == h for p, h in tools.items())
    data = {'schema_version': 1, 'success': result.wasSuccessful() and unchanged,
            'tests': result.testsRun, 'passed': result.testsRun - len(result.errors) - len(result.failures),
            'failures': [{'test': str(t), 'traceback': text} for t, text in result.errors + result.failures],
            'tool_sources': tools, 'source_unchanged': unchanged, 'execution': context(),
            'scope': '九项许可材料检查及五项双构建来源检查，覆盖实际文件、独立构建目录、保存点与源码摘要。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    return 0 if data['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
