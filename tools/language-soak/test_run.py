"""长测证据入口的回归，只在项目指定的远端工作区执行。"""
from pathlib import Path
import tempfile
import unittest

import run


class SoakEvidenceTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(dir=run.ROOT / '.env')
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.source = self.base / 'sdk'
        self.vendor = self.source / 'vendor'
        self.consumer = self.base / 'consumer'
        self.patch = self.source / 'third_party/num-bigint'
        self.core = self.source / 'crates/scheme'
        for directory in (self.vendor / 'num-bigint', self.consumer, self.patch, self.core):
            directory.mkdir(parents=True)
            (directory / 'Cargo.toml').touch()
        (self.source / 'Cargo.toml').write_text('[patch.crates-io]\nnum-bigint={path="third_party/num-bigint"}\n')
        self.packages = [dict(name=name, manifest_path=str(path / 'Cargo.toml'), source=None)
                         for name, path in [('language-soak', self.consumer), ('parrot-scheme-rust', self.core),
                                            ('num-bigint', self.patch)]]

    def resolve(self):
        return run.check_resolution(dict(packages=self.packages), self.consumer, self.source,
                                    self.vendor, run.patch_paths(self.source))

    def test_consumer_resolves_patched_copy_inside_selected_source(self):
        self.assertEqual(self.resolve()['num-bigint'], str(self.patch / 'Cargo.toml'))

    def test_same_version_from_registry_is_rejected(self):
        self.packages[-1].update(source='registry+example', manifest_path=str(self.vendor / 'num-bigint/Cargo.toml'))
        with self.assertRaises(ValueError):
            self.resolve()

    def test_missing_patch_is_rejected(self):
        self.packages.pop()
        with self.assertRaises(ValueError):
            self.resolve()

    def test_unmodified_legacy_sdk_has_no_required_patch(self):
        (self.source / 'Cargo.toml').write_text('[workspace]\n')
        self.packages[-1].update(source='registry+example', manifest_path=str(self.vendor / 'num-bigint/Cargo.toml'))
        self.assertEqual(set(self.resolve()), {'parrot-scheme-rust'})

    def test_source_snapshot_detects_new_removed_and_modified_inputs(self):
        before = run.language_sources(self.source)
        (self.patch / 'lib.rs').write_text('pub const VALUE: u8 = 1;')
        after = run.language_sources(self.source)
        self.assertNotEqual(before, after)
        (self.patch / 'lib.rs').write_text('pub const VALUE: u8 = 2;')
        self.assertNotEqual(after, run.language_sources(self.source))
        (self.patch / 'lib.rs').unlink()
        self.assertEqual(before, run.language_sources(self.source))

    def test_incorrect_intermediate_counts_are_rejected_despite_valid_terminal(self):
        first = dict(cycles=1, cancellations=101, resource_failures=101, async_retired=101,
                     executor_jobs=25, evaluations=1843)
        last = dict(cycles=26, cancellations=126, resource_failures=126, async_retired=126,
                    executor_jobs=30, evaluations=2298)
        run.check_sample_counts([first, last])
        for field in ('evaluations', 'executor_jobs', 'cancellations', 'resource_failures', 'async_retired'):
            with self.subTest(field=field), self.assertRaises(ValueError):
                run.check_sample_counts([{**first, field: first[field] - 1}, last])


if __name__ == '__main__':
    if Path.cwd() != run.ROOT:
        raise SystemExit('只允许在指定远端运行')
    unittest.main()
