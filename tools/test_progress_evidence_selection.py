#!/usr/bin/env python3
"""远端验证证据登记入口先拒绝非法任务选择，不污染实际追踪来源。"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[1]


class SelectionTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=ROOT / '.env')
        self.source = Path(self.temporary.name) / 'source.json'
        self.identity = 'selection-fixture-' + uuid.uuid4().hex
        self.destination = ROOT / 'docs/progress/evidence' / self.identity
        self.current = (ROOT / 'docs/progress/current.json').read_bytes()

    def tearDown(self):
        self.assertEqual((ROOT / 'docs/progress/current.json').read_bytes(), self.current)
        shutil.rmtree(self.destination, ignore_errors=True)
        self.temporary.cleanup()

    def invoke(self, *selection):
        return subprocess.run(
            [sys.executable, str(ROOT / 'tools/progress_evidence.py'), '--kind', 'validation',
             '--source', str(self.source), '--id', self.identity, '--title', '临时测试夹具',
             *selection], cwd=ROOT, text=True, capture_output=True, timeout=30)

    def rejected(self, *selection):
        result = self.invoke(*selection)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('包含重复或未知任务', result.stderr)
        self.assertFalse(self.destination.exists())
        self.assertNotIn('FileNotFoundError', result.stderr)

    def test_duplicate_tasks_rejected_before_source_read(self):
        self.rejected('--task', 'T03-05', '--task', 'T03-05')

    def test_unknown_task_rejected_before_source_read(self):
        self.rejected('--task', 'T99-99')

    def test_duplicate_verification_rejected_before_source_read(self):
        self.rejected('--task', 'T06-03', '--verified-task', 'T06-03',
                      '--verified-task', 'T06-03')

    def test_verification_outside_batch_rejected_before_source_read(self):
        self.rejected('--task', 'T06-03', '--verified-task', 'T03-05')

    def test_valid_batch_preserves_task_order(self):
        self.source.write_text(json.dumps({'success': True, 'tests': 1}))
        result = self.invoke('--task', 'T06-03', '--task', 'T03-05')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)['task_ids'], ['T06-03', 'T03-05'])
        self.assertEqual(json.loads(result.stdout)['verified_task_ids'], [])

    def test_valid_explicit_verification_is_preserved(self):
        self.source.write_text(json.dumps({'success': True, 'tests': 1}))
        result = self.invoke('--task', 'T06-03', '--verified-task', 'T06-03')
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads((self.destination / 'report.json').read_text())
        self.assertEqual(report['verified_task_ids'], ['T06-03'])


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    result = unittest.TextTestRunner(verbosity=2).run(
        unittest.defaultTestLoader.loadTestsFromTestCase(SelectionTests))
    with report.open('x') as stream:
        json.dump({'schema_version': 1, 'success': result.wasSuccessful(),
                   'tests': result.testsRun,
                   'passed': result.testsRun - len(result.errors) - len(result.failures),
                   'scope': '真实证据登记子进程六项：四类非法任务选择在读源和落盘前拒绝，两类合法选择保留顺序与明确裁定。临时夹具清理，实际current逐字节不变；不裁定语言或设备。'},
                  stream, ensure_ascii=False, indent=2)
    return 0 if result.wasSuccessful() else 1


if __name__ == '__main__':
    raise SystemExit(main())
