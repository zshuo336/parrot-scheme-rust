"""宿主 SDK 来源、包外依赖配置及 Cargo 原始记录的回归。"""
import json
from pathlib import Path
import tempfile
import tomllib
import unittest

from host_sdk_consumer import check_consumer_receipt, configure_consumer, resolved_manifests
from run_async_signature_review import sources


class HostSdkInputs(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve() / "relocated sdk"
        self.consumer = self.root.parent / "consumer"
        self.consumer.mkdir()
        for name in ("vendor", ".cargo", "crates/scheme", "third_party/num-bigint", "patches/numeric"):
            (self.root / name).mkdir(parents=True)
        patch = '[patch.crates-io]\nnum-bigint = { path = "third_party/num-bigint" }\n'
        (self.root / "Cargo.toml").write_text(patch)
        (self.root / ".cargo/scheme-dependencies.toml").write_text(patch)
        for name in ("crates/scheme/Cargo.toml", "third_party/num-bigint/Cargo.toml", "patches/numeric/change.patch"):
            (self.root / name).touch()

    def metadata(self, expected):
        return dict(packages=[dict(id=n, name=n, source=None, manifest_path=str(p)) for n, p in expected.items()],
                    resolve=dict(nodes=[dict(id=name) for name in expected]))

    def test_fingerprint_includes_patch_policy_and_patched_sources(self):
        first = sources(self.root)
        for name in ("third_party/num-bigint/Cargo.toml", ".cargo/scheme-dependencies.toml", "patches/numeric/change.patch"):
            with self.subTest(name=name):
                (self.root / name).write_text("updated")
                self.assertNotEqual(sources(self.root)[name], first[name])

    def test_relocated_consumer_uses_candidate_vendor_and_patch_paths(self):
        expected = configure_consumer(self.root, self.consumer)
        config = tomllib.loads((self.consumer / ".cargo/config.toml").read_text())
        source = config["source"]["crates-io"]["replace-with"]
        self.assertEqual(config["source"][source]["directory"], str(self.root / "vendor"))
        self.assertEqual(Path(config["patch"]["crates-io"]["num-bigint"]["path"]) / "Cargo.toml",
                         expected["num-bigint"])
        (self.root / ".cargo/scheme-dependencies.toml").write_text("[patch.crates-io]\n")
        with self.assertRaises(ValueError):
            configure_consumer(self.root, self.consumer)

    def test_historical_sdk_without_numeric_patch(self):
        (self.root / "Cargo.toml").write_text("[workspace]\n")
        (self.root / ".cargo/scheme-dependencies.toml").unlink()
        expected = configure_consumer(self.root, self.consumer)
        self.assertEqual(set(expected), {"parrot-scheme-rust"})
        config = tomllib.loads((self.consumer / ".cargo/config.toml").read_text())
        self.assertNotIn("patch", config)

    def test_rejects_registry_copy_and_another_candidate(self):
        expected = configure_consumer(self.root, self.consumer)
        for changes in (dict(source="registry+test"), dict(manifest_path=str(self.consumer / "Cargo.toml"))):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                metadata = self.metadata(expected)
                metadata["packages"][-1].update(changes)
                resolved_manifests(metadata, expected)

    def test_rejects_missing_and_duplicate_resolved_dependencies(self):
        expected = configure_consumer(self.root, self.consumer)
        metadata = self.metadata(expected)
        metadata["resolve"]["nodes"].pop()
        with self.assertRaises(ValueError):
            resolved_manifests(metadata, expected)
        metadata = self.metadata(expected)
        metadata["packages"].append(metadata["packages"][-1])
        with self.assertRaises(ValueError):
            resolved_manifests(metadata, expected)

    def test_receipt_is_recomputed_from_the_successful_command(self):
        expected = configure_consumer(self.root, self.consumer)
        raw = self.metadata(expected)
        step = dict(command=["cargo", "metadata", "--offline", "--locked", "--format-version", "1"],
                    exit_code=0, stdout=json.dumps(raw))
        report = dict(steps=[step], resolved_manifests={n: str(p) for n, p in expected.items()})
        check_consumer_receipt(report, self.root, False)
        with self.assertRaises(ValueError):
            check_consumer_receipt(report, self.root, True)
        with self.assertRaises(ValueError):
            check_consumer_receipt(dict(report, steps=[step, step]), self.root, False)
        with self.assertRaises(ValueError):
            check_consumer_receipt(dict(report, resolved_manifests={}), self.root, False)


if __name__ == "__main__":
    unittest.main()
