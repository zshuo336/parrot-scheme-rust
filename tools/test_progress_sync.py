#!/usr/bin/env python3
"""仅在远端验证进度同步不会丢失或改写已登记证据。"""
import argparse
from copy import deepcopy
import io
import json
from pathlib import Path
import unittest

from check_progress_sync import conflicts
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


class SyncGuardTests(unittest.TestCase):
    def setUp(self):
        self.old = {'batches': [{'id': 'r1', 'sha256': 'a', 'verified_task_ids': []}]}

    def test_accepts_unchanged_history(self):
        self.assertEqual(conflicts(self.old, deepcopy(self.old)), [])

    def test_accepts_append_and_headline_changes(self):
        proposed = deepcopy(self.old)
        proposed.update(headline='新的进展')
        proposed['batches'].append({'id': 'r2', 'sha256': 'b'})
        self.assertEqual(conflicts(self.old, proposed), [])

    def test_rejects_missing_remote_batch(self):
        self.assertEqual(conflicts(self.old, {'batches': []}), ['r1'])

    def test_rejects_changed_digest(self):
        proposed = deepcopy(self.old)
        proposed['batches'][0]['sha256'] = 'c'
        self.assertEqual(conflicts(self.old, proposed), ['r1'])

    def test_rejects_changed_task_verdict(self):
        proposed = deepcopy(self.old)
        proposed['batches'][0]['verified_task_ids'] = ['T04-04']
        self.assertEqual(conflicts(self.old, proposed), ['r1'])

    def test_rejects_duplicate_and_malformed_ids(self):
        for proposed in [
            {'batches': self.old['batches'] * 2}, {'batches': [{}]},
            {'batches': [{'id': ''}]}, {'batches': [{'id': 1}]}, {'batches': None}, {},
        ]:
            with self.subTest(proposed=proposed):
                with self.assertRaises(ValueError):
                    conflicts(self.old, proposed)

    def test_accepts_empty_initial_history(self):
        self.assertEqual(conflicts({'batches': []}, self.old), [])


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
    result = unittest.TextTestRunner(stream=stream, verbosity=2).run(
        unittest.defaultTestLoader.loadTestsFromTestCase(SyncGuardTests))
    report = {
        'schema_version': 1, 'success': result.wasSuccessful(), 'tests': result.testsRun,
        'stdout': stream.getvalue(), 'execution': context(),
        'scope': '验证进度同步的历史批次追加、缺失/摘要/裁定变更拒绝和非法输入；不证明不合作的并发写入或源码备份。',
    }
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(stream.getvalue(), end='')
    return 0 if result.wasSuccessful() else 1


if __name__ == '__main__':
    raise SystemExit(main())
