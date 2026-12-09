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


class ReferenceRecipeTests(unittest.TestCase):
    def setUp(self):
        from hashlib import sha256
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        directory = self.root / 'patches/jvm'
        directory.mkdir(parents=True)
        self.entries = []
        for name, before, after in [('first', 'old', 'middle'), ('second', 'middle', 'new')]:
            patch = directory / (name + '.patch')
            patch.write_text(name)
            self.entries.append(dict(patch=str(patch.relative_to(self.root)),
                                     sha256=sha256(patch.read_bytes()).hexdigest(),
                                     files={'Compiler.java': [before, after]}))

    def resolve(self, recipe):
        from current_jvm import reference_inputs
        return reference_inputs(self.root, recipe, {'Compiler.java': 'old', 'Engine.java': 'same'})

    def test_legacy_single_patch(self):
        patches, files = self.resolve(self.entries[0])
        self.assertEqual([p.name for p in patches], ['first.patch'])
        self.assertEqual(files, {'Compiler.java': 'middle', 'Engine.java': 'same'})

    def test_multiple_patches_change_the_same_file_in_order(self):
        patches, files = self.resolve({'patches': self.entries})
        self.assertEqual([p.name for p in patches], ['first.patch', 'second.patch'])
        self.assertEqual(files, {'Compiler.java': 'new', 'Engine.java': 'same'})

    def test_changed_second_patch_is_rejected(self):
        (self.root / self.entries[1]['patch']).write_text('different')
        with self.assertRaisesRegex(ValueError, '补丁摘要'):
            self.resolve({'patches': self.entries})

    def test_wrong_source_or_patch_order_is_rejected(self):
        with self.assertRaisesRegex(ValueError, '修订前源码'):
            self.resolve({'patches': self.entries[::-1]})

    def test_empty_recipe_is_rejected(self):
        with self.assertRaisesRegex(ValueError, '缺少补丁'):
            self.resolve({'patches': []})
