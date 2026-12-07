import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from rk3576 import accept


class BoardAcceptance(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.kit = Path(temporary.name)
        self.qemu = self.kit / 'qemu'
        self.qemu.touch()
        manifest = dict(candidate='example', target='aarch64-unknown-linux-musl', files={},
                        case_count=2, corpus_reference={'revision': 'current'}, jvm_reference_sha256='reference')
        (self.kit / 'manifest.json').write_text(json.dumps(manifest))
        cases = [dict(id=name, program='42', expected='42\n') for name in ('first', 'second')]
        (self.kit / 'cases.json').write_text(json.dumps(cases))
        self.report = {'cases': []}
        self.ok = subprocess.CompletedProcess([], 0, stdout=b'42\n', stderr=b'')
        self.timeout = subprocess.TimeoutExpired([], 60, output=b'42\n')

    def test_case_timeout_preserves_output_and_runs_remaining_cases(self):
        with patch.object(accept.subprocess, 'run', side_effect=[self.ok, self.timeout, self.ok]):
            self.assertFalse(accept.run_suite(self.kit, self.qemu, self.report))
        first, second = self.report['cases']
        self.assertTrue(first['timed_out'])
        self.assertEqual(first['stdout'], '42\n')
        self.assertFalse(first['passed'])
        self.assertTrue(second['passed'])
        self.assertEqual(self.report['passed_tests'], 1)
        self.assertEqual(self.report['failed_tests'], 1)
        self.assertEqual(self.report['unexecuted_tests'], 0)
        self.assertEqual(self.report['corpus_reference'], {'revision': 'current'})

    def test_startup_timeout_with_expected_output_cannot_pass(self):
        with patch.object(accept.subprocess, 'run', side_effect=self.timeout), self.assertRaises(ValueError):
            accept.run_suite(self.kit, self.qemu, self.report)
        self.assertTrue(self.report['cli']['timed_out'])
        self.assertEqual(self.report['tests'], 0)
        self.assertEqual(self.report['unexecuted_tests'], 2)

    def test_interruption_preserves_finished_count(self):
        with patch.object(accept.subprocess, 'run', side_effect=[self.ok, self.ok, OSError()]), self.assertRaises(OSError):
            accept.run_suite(self.kit, self.qemu, self.report)
        self.assertEqual(self.report['tests'], 1)
        self.assertEqual(self.report['unexecuted_tests'], 1)
