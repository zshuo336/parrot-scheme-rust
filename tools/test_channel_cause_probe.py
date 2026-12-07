"""通道关闭子进程退出状态与注入命中记录的判定。"""
import hashlib
import io
import json
from pathlib import Path
import signal
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from run_channel_cause_probe import METHOD, classify, restore_candidate, sample, sha


class ChannelCauseProbeTest(unittest.TestCase):
    def row(self, mode="once", count=1):
        size = 0 if mode == "calibrate" else 24
        marker = "CHANNEL_CAUSE_DENIED\n" if count else ""
        return dict(kind="fatal", mode=mode, requested_size=size, exit_code=0,
                    stdout=(f"test {METHOD} ... ok\n\ntest result: ok. 1 passed; 0 failed; "
                            "0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n"),
                    stderr=marker + f"CHANNEL_CAUSE_RETURN 25 24 {count}\n")

    def test_calibration_is_not_recovery(self):
        self.assertEqual(classify(self.row("calibrate", 0)), ("calibrated", 24))
        self.assertEqual(classify(self.row("once", 0)), ("unclassified", None))

    def test_refusals_match_requested_mode_and_size(self):
        self.assertEqual(classify(self.row()), ("recovered", None))
        self.assertEqual(classify(self.row("persistent", 2)), ("recovered", None))
        self.assertEqual(classify(self.row("once", 2)), ("unclassified", None))
        self.assertEqual(classify(dict(self.row(), requested_size=32)), ("unclassified", None))

    def test_aborted_process_requires_signal_marker_and_size(self):
        row = dict(self.row(), exit_code=-signal.SIGABRT,
                   stderr="CHANNEL_CAUSE_DENIED\nmemory allocation of 24 bytes failed\n")
        self.assertEqual(classify(row), ("allocator-abort", None))
        for change in (dict(exit_code=101), dict(stderr="memory allocation of 24 bytes failed\n"),
                       dict(requested_size=8), dict(stderr=row["stderr"] + "CHANNEL_CAUSE_DENIED\n")):
            with self.subTest(change=change):
                self.assertEqual(classify(dict(row, **change)), ("unclassified", None))

    def test_missing_test_or_wrong_message_is_not_recovered(self):
        for change in (dict(stdout="0 passed; 0 failed;"), dict(kind="io")):
            with self.subTest(change=change):
                self.assertEqual(classify(dict(self.row(), **change)), ("unclassified", None))

    def test_timeout_preserves_partial_output(self):
        failure = subprocess.TimeoutExpired("probe", 90, output=b"partial", stderr=b"partial error")
        with patch("run_channel_cause_probe.subprocess.run", side_effect=failure):
            row = sample("probe", ".", {}, "io", "once", 24)
        self.assertEqual((row["outcome"], row["exit_code"], row["stdout"], row["stderr"]),
                         ("timeout", None, "partial", "partial error"))

    def test_requires_exactly_one_named_method_and_one_summary(self):
        row = self.row()
        log = row["stdout"]
        for wrong in (log.replace(METHOD, "different_method"), log.replace("1 passed", "11 passed"),
                      log.replace("0 ignored", "1 ignored"), log.replace("0 filtered", "1 filtered"),
                      log.split("\n", 1)[1], log + log):
            with self.subTest(log=wrong):
                self.assertEqual(classify(dict(row, stdout=wrong)), ("unclassified", None))


class CandidateRestoreTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.destination = self.root / "restored"
        self.candidate = self.root / ".runtime/candidate"
        self.parent = self.root / ".runtime/parent/candidate-overlay.tar.gz"
        self.parent.parent.mkdir(parents=True)
        self.candidate.mkdir()
        base = self.root / "dist/base.tar.gz"
        base.parent.mkdir()
        self.archive(base, {"parrot-scheme-sdk/Cargo.toml": b"base",
                            "parrot-scheme-sdk/Cargo.lock": b"base"})
        self.archive(self.parent, {"Cargo.toml": b"intermediate", "Cargo.lock": b"parent"})
        overlay = self.candidate / "candidate-overlay.tar.gz"
        self.archive(overlay, {"Cargo.toml": b"last", "note.txt": b"outside language scope"})
        self.proof = dict(base_archive="dist/base.tar.gz", base_sha256=sha(base),
                          overlay_sha256=sha(overlay))

    @staticmethod
    def archive(path, files):
        with tarfile.open(path, "w:gz") as archive:
            for name, data in files.items():
                member = tarfile.TarInfo(name)
                member.size = len(data)
                archive.addfile(member, io.BytesIO(data))

    def prepare(self, layered):
        expected = {"Cargo.toml": b"last", "Cargo.lock": b"parent" if layered else b"base"}
        manifest = self.candidate / "language.json"
        manifest.write_text(json.dumps({k: hashlib.sha256(v).hexdigest() for k, v in expected.items()}))
        self.proof["language_manifest_sha256"] = sha(manifest)
        if layered:
            self.proof.update(parent_overlay=str(self.parent.relative_to(self.root)),
                              parent_overlay_sha256=sha(self.parent))
        (self.candidate / "reconstruction.json").write_text(json.dumps(self.proof))

    def test_parent_then_candidate_only_apply_manifest_members(self):
        self.prepare(True)
        inputs = {}
        kit, _ = restore_candidate(self.root, self.candidate, self.destination, inputs)
        self.assertEqual(inputs[self.parent], sha(self.parent))
        self.assertEqual((kit / "Cargo.toml").read_bytes(), b"last")
        self.assertEqual((kit / "Cargo.lock").read_bytes(), b"parent")
        self.assertFalse((kit / "note.txt").exists())

    def test_legacy_candidate_without_parent(self):
        self.prepare(False)
        inputs = {}
        kit, _ = restore_candidate(self.root, self.candidate, self.destination, inputs)
        self.assertNotIn(self.parent, inputs)
        self.assertEqual((kit / "Cargo.lock").read_bytes(), b"base")

    def test_changed_parent_fails_before_extraction(self):
        self.prepare(True)
        self.parent.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            restore_candidate(self.root, self.candidate, self.destination, {})
        self.assertFalse(self.destination.exists())

    def test_complete_sdk_without_an_overlay(self):
        self.prepare(False)
        manifest = self.candidate / "language.json"
        expected = json.loads(manifest.read_bytes())
        expected["Cargo.toml"] = hashlib.sha256(b"base").hexdigest()
        manifest.write_text(json.dumps(expected))
        del self.proof["overlay_sha256"]
        self.proof.update(source_kind="sdk", language_manifest_sha256=sha(manifest))
        (self.candidate / "reconstruction.json").write_text(json.dumps(self.proof))
        kit, restored = restore_candidate(self.root, self.candidate, self.destination, {})
        self.assertEqual(restored, expected)
        self.assertEqual((kit / "Cargo.toml").read_bytes(), b"base")

    def test_complete_sdk_rejects_an_overlay(self):
        self.prepare(True)
        self.proof["source_kind"] = "sdk"
        (self.candidate / "reconstruction.json").write_text(json.dumps(self.proof))
        with self.assertRaisesRegex(ValueError, "额外的增量"):
            restore_candidate(self.root, self.candidate, self.destination, {})


if __name__ == "__main__":
    unittest.main()
