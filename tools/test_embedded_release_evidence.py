"""针对目标包验收的历史输入、同源二进制和逐例结果回归。"""
from pathlib import Path
import hashlib
import json
import tempfile
import unittest
from unittest.mock import patch

import current_jvm

from build_mcu_kit import shared_case_ids
from build_rk3576_kit import arm_binaries, matching_cases, sha


class CurrentCorpusEvidence(unittest.TestCase):
    def test_reference_is_bound_to_snapshot_and_regression_programs(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            snapshot = root / 'snapshot.json'
            corpus = root / 'programs.json'
            config = root / 'config.json'
            snapshot.write_text(json.dumps(dict(upstream='local-jvm', base_commit='current', archive_sha256='current-archive')))
            corpus.write_text('[]')
            checksum = hashlib.sha256(corpus.read_bytes()).hexdigest()
            config.write_text(json.dumps(dict(regression_corpus=corpus.name, regression_corpus_sha256=checksum)))
            identity = dict(upstream='local-jvm', revision='current', archive_sha256='current-archive',
                            regression_corpus_sha256=checksum)
            with patch.object(current_jvm, 'ROOT', root), patch.object(current_jvm, 'CONFIG', config), \
                    patch.object(current_jvm, 'current_manifest', return_value=snapshot):
                observed = dict(corpus_reference=identity)
                self.assertEqual(current_jvm.current_corpus_identity(observed), identity)
                for field in identity:
                    with self.subTest(field=field), self.assertRaises(ValueError):
                        current_jvm.current_corpus_identity(dict(corpus_reference={**identity, field:'stale'}))
                corpus.write_text('[1]')
                with self.assertRaises(ValueError):
                    current_jvm.current_corpus_identity(observed)


class ArmReleaseEvidence(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        directory = self.root / ".env/artifacts"
        directory.mkdir(parents=True)
        self.emulator = self.root / ".env/qemu"
        self.cli = directory / "parrot-scheme-rust"
        self.probe = directory / "scheme-probe"
        def product(path):
            path.write_bytes(path.name.encode())
            return dict(path=str(path.relative_to(self.root)), arm64_elf=True,
                        bytes=path.stat().st_size, sha256=sha(path))
        self.arm = dict(schema_version=2, cpu="cortex-a72", products=[product(self.probe)],
                        cli_product=dict(product(self.cli), smoke_step=0),
                        steps=[dict(command=[str(self.emulator), "-cpu", "cortex-a72", str(self.cli),
                                             "-e", "(+ 40 2)"], exit_code=0, stdout="42\n", stderr="")])

    def test_both_binaries_are_bound_to_the_observed_cli_command(self):
        self.assertEqual(arm_binaries(self.root, self.arm, self.emulator)[:2], (self.probe, self.cli))
        self.arm["steps"][0]["command"][3] = str(self.probe)
        with self.assertRaises(ValueError):
            arm_binaries(self.root, self.arm, self.emulator)

    def test_same_size_cli_replacement_is_rejected(self):
        self.cli.write_bytes(b"x" * self.cli.stat().st_size)
        with self.assertRaises(ValueError):
            arm_binaries(self.root, self.arm, self.emulator)

    def test_incomplete_current_report_cannot_use_historical_fallback(self):
        del self.arm["cli_product"]
        with self.assertRaises(ValueError):
            arm_binaries(self.root, self.arm, self.emulator)
        self.arm["schema_version"] = 1
        _, cli, origin = arm_binaries(self.root, self.arm, self.emulator)
        self.assertEqual(cli, self.cli)
        self.assertEqual(origin, "制包时与独立构建比对")

    def test_failed_cli_output_is_rejected(self):
        self.arm["steps"][0]["stdout"] = "41\n"
        with self.assertRaises(ValueError):
            arm_binaries(self.root, self.arm, self.emulator)

    def test_equal_counts_do_not_hide_duplicate_ids_or_different_values(self):
        ref = [dict(id=i, passed=True, java=i, rust=i) for i in ("a", "b")]
        arm = [dict(id=i, passed=True, arm=i, expected_java=i) for i in ("b", "a")]
        self.assertTrue(matching_cases(arm, ref))
        self.assertFalse(matching_cases([arm[0], arm[0]], ref))
        arm[0]["arm"] = "wrong"
        self.assertFalse(matching_cases(arm, ref))


class McuReleaseEvidence(unittest.TestCase):
    def setUp(self):
        self.fixed = {"crates/scheme/src/lib.rs": "language", "third_party/num/lib.rs": "number"}
        self.ref = dict(source_digests=self.fixed.copy(), unchanged_during_verification=True,
                        total=1, passed=1, failed=0, cases=[dict(id="a", passed=True, java=1, rust=1)])

    def test_full_source_manifest_with_and_without_crate_subset(self):
        self.assertEqual(shared_case_ids(self.ref, self.fixed), ["a"])
        self.ref["rust_sources"] = {"crates/scheme/src/lib.rs": "language"}
        self.assertEqual(shared_case_ids(self.ref, self.fixed), ["a"])
        self.ref["source_digests"]["third_party/num/lib.rs"] = "changed"
        with self.assertRaises(ValueError):
            shared_case_ids(self.ref, self.fixed)

    def test_different_runtime_values_and_incorrect_totals_are_rejected(self):
        with self.assertRaises(ValueError):
            shared_case_ids(dict(self.ref, passed=0), self.fixed)
        self.ref["cases"][0]["java"] = 2
        with self.assertRaises(ValueError):
            shared_case_ids(self.ref, self.fixed)


if __name__ == "__main__":
    unittest.main()
