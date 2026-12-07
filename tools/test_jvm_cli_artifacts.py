import os
import tempfile
import unittest
from pathlib import Path

from jvm_cli_artifacts import fingerprints, reviewed_artifacts


class JvmCliArtifacts(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.jar = self.root / 'scheme-cli.jar'
        self.deps = [self.root / name for name in ('first.jar', 'second.jar')]
        for path in [self.jar, *self.deps]:
            path.write_bytes(path.name.encode())
        self.review = dict(success=True, source_unchanged=True, cli_artifacts_unchanged=True,
                           cli_artifacts=fingerprints(self.root, [self.jar, *self.deps]), steps=[
            dict(exit_code=0, command=['javac', '-cp', os.pathsep.join(map(str, self.deps))]),
            dict(exit_code=0, command=['java', '-Dcli.jar=' + str(self.jar)])])

    def verify(self, required=True):
        return reviewed_artifacts(self.root, self.jar, self.review, required=required)

    def test_accepts_the_junit_jar_and_dependencies(self):
        self.assertEqual(self.verify(), self.review['cli_artifacts'])

    def test_replaced_cli_at_same_path(self):
        self.jar.write_bytes(b'another build')
        with self.assertRaises(ValueError):
            self.verify()

    def test_replaced_runtime_dependency(self):
        self.deps[1].write_bytes(b'changed')
        with self.assertRaises(ValueError):
            self.verify()

    def test_unrecorded_classpath_entry(self):
        del self.review['cli_artifacts']['first.jar']
        with self.assertRaises(ValueError):
            self.verify()

    def test_change_during_junit_rejects_matching_current_bytes(self):
        self.review['cli_artifacts_unchanged'] = False
        with self.assertRaises(ValueError):
            self.verify()

    def test_legacy_receipt_cannot_satisfy_a_bound_review(self):
        del self.review['cli_artifacts']
        self.assertIsNone(self.verify(required=False))
        with self.assertRaises(ValueError):
            self.verify()
