"""JVM 更新清单必须保留权限变化，并核对归档的真实成员。"""
import hashlib
import io
import json
from pathlib import Path
import tarfile
import tempfile
import shutil
import unittest
from unittest.mock import patch

import progress_evidence as evidence
import review_jvm_update as review


class SnapshotInventoryTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.path = root / '.runtime' / 'batch' / 'input.json'
        self.path.parent.mkdir(parents=True)
        override = patch.object(review, 'ROOT', root)
        override.start()
        self.addCleanup(override.stop)
        self.archive = self.path.with_name('input.tar')

    def snapshot(self, names=('engine',)):
        body = b'language'
        with tarfile.open(self.archive, 'w') as tree:
            for name in names:
                member = tarfile.TarInfo(name)
                member.mode, member.size = 0o755, len(body)
                tree.addfile(member, io.BytesIO(body))
        self.manifest = dict(kind='working-tree', upstream='../languages/parrot-scheme-jvm',
                             base_commit='fixture', status=[], files={'engine': hashlib.sha256(body).hexdigest()},
                             modes={'engine': 0o755}, archive_sha256=hashlib.sha256(self.archive.read_bytes()).hexdigest())
        self.path.write_text(json.dumps(self.manifest))

    def test_receipt_includes_archive_and_manifest_digests(self):
        self.snapshot()
        identity, entries = review.inventory(self.path)
        self.assertEqual(identity['manifest_sha256'], hashlib.sha256(self.path.read_bytes()).hexdigest())
        self.assertEqual(identity['archive_sha256'], self.manifest['archive_sha256'])
        self.assertEqual(entries, {'engine': (self.manifest['files']['engine'], 0o755)})

    def test_detects_content_mode_addition_and_removal(self):
        before = {'a': ('a', 0o644), 'c': ('c', 0o644), 'd': ('d', 0o644), 'e': ('e', 0o644)}
        after = {'b': ('b', 0o644), 'c': ('C', 0o644), 'd': ('d', 0o755), 'e': ('e', 0o644)}
        rows = review.changes(before, after)
        self.assertEqual([(r['path'], r['kind']) for r in rows],
                         [('a', '删除'), ('b', '新增'), ('c', '修改'), ('d', '修改')])
        self.assertEqual((rows[-1]['before_mode'], rows[-1]['after_mode']), (0o644, 0o755))

    def test_rejects_inconsistent_manifests(self):
        for field, replacement in [('modes', {'engine': 0o644}), ('files', {'engine': '0' * 64}),
                                   ('archive_sha256', '0' * 64), ('kind', 'other')]:
            with self.subTest(field=field):
                self.snapshot()
                self.manifest[field] = replacement
                self.path.write_text(json.dumps(self.manifest))
                with self.assertRaises(ValueError):
                    review.inventory(self.path)

    def test_rejects_extra_or_duplicate_member(self):
        for names in [('engine', 'extra'), ('engine', 'engine')]:
            with self.subTest(names=names):
                self.snapshot(names)
                with self.assertRaises(ValueError):
                    review.inventory(self.path)


    def test_registration_rechecks_both_archives_and_all_delta_fields(self):
        self.snapshot()
        previous = self.path.parent.with_name('previous') / 'input.json'
        shutil.copytree(self.path.parent, previous.parent)
        old = json.loads(previous.read_bytes())
        old['base_commit'] = 'previous-fixture'
        previous.write_text(json.dumps(old))
        root = self.path.parents[2]
        with patch.object(review, 'current_manifest', return_value=self.path), patch.object(evidence, 'ROOT', root):
            report = review.compare_snapshots(previous)
            self.assertEqual(evidence.verify_inventory(report, previous)['files'], 1)
            report['previous_snapshot'] = str(previous.relative_to(root))
            self.assertEqual(evidence.verify_inventory(report)['changes'], 0)
            for key, value in [('previous', report['current']), ('current', old), ('tests', True),
                               ('changes', [{}]), ('total_changes', False), ('schema_version', 1), ('success', 1)]:
                with self.subTest(field=key), self.assertRaises(ValueError):
                    evidence.verify_inventory(dict(report, **{key: value}))
            with self.assertRaises(ValueError):
                evidence.verify_inventory(report, self.path)
            with self.assertRaises(ValueError):
                review.compare_snapshots(self.path)
            previous.with_name('input.tar').write_bytes(b'changed')
            with self.assertRaises(ValueError):
                evidence.verify_inventory(report)


if __name__ == '__main__':
    unittest.main()
