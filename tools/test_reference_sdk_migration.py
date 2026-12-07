"""离线 SDK 的 Rust 测试记录必须唯一，缺失或歧义均拒绝。"""
from collections import Counter
from types import SimpleNamespace
import unittest

from audit_reference_sdk_migration import sdk_test, suite_passes, working_snapshot


class SdkTestIdentity(unittest.TestCase):
    path = "crates/cli/tests/support/java_repl.rs::example"

    def test_exact_name(self):
        self.assertEqual(sdk_test("module::example", Counter({"module::example": 1})), "module::example")

    def test_old_path_resolves_unique_name(self):
        self.assertEqual(sdk_test(self.path, Counter({"repl::example": 1})), "repl::example")

    def test_bare_function_resolves_unique_name(self):
        self.assertEqual(sdk_test("example", Counter({"mod::example": 1})), "mod::example")

    def test_bare_function_refuses_ambiguous_modules(self):
        with self.assertRaises(ValueError):
            sdk_test("example", Counter({"a::example": 1, "b::example": 1}))

    def test_bare_function_refuses_collision_with_root(self):
        with self.assertRaises(ValueError):
            sdk_test("example", Counter({"example": 1, "mod::example": 1}))

    def test_refuses_absent(self):
        with self.assertRaises(ValueError):
            sdk_test("repl::example", Counter())

    def test_refuses_duplicate(self):
        with self.assertRaises(ValueError):
            sdk_test(self.path, Counter({"repl::example": 2}))

    def test_refuses_ambiguous_short_name(self):
        with self.assertRaises(ValueError):
            sdk_test(self.path, Counter({"first::example": 1, "second::example": 1}))

    def test_refuses_absent_source(self):
        with self.assertRaises(ValueError):
            sdk_test("crates/missing/file.rs::example", Counter({"example": 1}))


class SdkProfileEvidence(unittest.TestCase):
    def setUp(self):
        self.std = dict(command=["cargo", "test", "--workspace"], exit_code=0,
                        stdout="test full_case ... ok\n")
        self.nostd = dict(command=["cargo", "test", "-p", "parrot-scheme-rust", "--no-default-features"],
                          exit_code=0, stdout="test embedded_case ... ok\n")
        self.report = dict(steps=[self.std, self.nostd], test_counts={"full-std": 1, "full-nostd": 1})

    def test_each_profile_reads_its_own_stdout(self):
        self.assertEqual(suite_passes(self.report, "full-std"), {"full_case": 1})
        self.assertEqual(suite_passes(self.report, "full-nostd"), {"embedded_case": 1})

    def test_missing_or_failed_embedded_suite(self):
        self.nostd["exit_code"] = 1
        with self.assertRaises(ValueError):
            suite_passes(self.report, "full-nostd")
        self.report["steps"].pop()
        with self.assertRaises(ValueError):
            suite_passes(self.report, "full-nostd")

    def test_snapshot_and_junit_are_required_together(self):
        for snapshot, junit in ((None, "report"), ("snapshot", None)):
            with self.assertRaisesRegex(ValueError, "冻结清单"):
                working_snapshot(SimpleNamespace(snapshot=snapshot, working_junit=junit),
                                 {}, {}, {}, {}, {})


if __name__ == "__main__":
    unittest.main()
