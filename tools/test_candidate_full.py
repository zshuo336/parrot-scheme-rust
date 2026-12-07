"""候选工作区全量回归入口的日志合同。"""
from collections import Counter
import json
from pathlib import Path
import unittest

from run_candidate_full import compare, expected_suites, suites


class FullRegressionTests(unittest.TestCase):
    def test_frozen_workspace_logs_match_candidate_inventory(self):
        root = Path(__file__).resolve().parents[1]
        inventory = json.loads((root / "docs/evidence/portable-jvm-20261204-r01-test-inventory.json").read_bytes())
        base = json.loads((root / inventory["base_report"]).read_bytes())
        for profile, expected_count in inventory["expected_counts"].items():
            with self.subTest(profile=profile):
                prior = suites(base["logs"][profile])
                self.assertEqual(sum(sum(v.values()) for v in prior.values()), base["counts"][profile])
                expected = expected_suites(base, inventory, profile)
                self.assertEqual(sum(sum(v.values()) for v in expected.values()), expected_count)
                for row in inventory["added"]:
                    self.assertEqual(expected[row["target"]][row["name"]], int(profile in row["profiles"]))
                for old, new in inventory["relocated_doctests"].items():
                    self.assertEqual(sum(names[old] for names in expected.values()), 0)
                    self.assertEqual(sum(names[new] for names in expected.values()),
                                     sum(names[old] for names in prior.values()))

    def test_moved_and_duplicated_names_are_reported_under_the_actual_target(self):
        expected = {"a": Counter(["x", "x"]), "b": Counter(["x"])}
        observed = {"a": Counter(["x"]), "b": Counter(["x", "x"])}
        issues = compare(expected, observed)
        self.assertEqual(issues["a"]["missing"], {"x": 1})
        self.assertEqual(issues["b"]["unexpected"], {"x": 1})

    def test_missing_empty_target_is_detected(self):
        self.assertFalse(compare({"empty": Counter()}, {})["empty"]["ran_target"])

    def test_replacement_requires_a_unique_previous_test_and_a_new_name(self):
        root = Path(__file__).resolve().parents[1]
        inventory = json.loads((root / "docs/evidence/jvm-language-delta-20261204-r01-test-inventory.json").read_bytes())
        base = json.loads((root / inventory["base_report"]).read_bytes())
        for profile in inventory["expected_counts"]:
            names = expected_suites(base, inventory, profile)
            for row in inventory["replaced"]:
                self.assertEqual((names[row["target"]][row["old"]],names[row["target"]][row["name"]]), (0,1))
        row = inventory["replaced"][0]
        row["old"] = row["name"]
        with self.assertRaisesRegex(ValueError,"测试替换"):
            expected_suites(base, inventory, "full-std")

    def test_partial_filtered_ignored_and_miscounted_logs_are_rejected(self):
        header = "     Running tests/demo.rs (target/debug/deps/demo-0123)\n"
        row = "test example ... ok\n"
        total = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;"
        for ending in ["", total.replace("0 filtered", "1 filtered"),
                       total.replace("0 ignored", "1 ignored"), total.replace("1 passed", "2 passed")]:
            with self.subTest(ending=ending), self.assertRaises(ValueError):
                suites(header + row + ending)


if __name__ == "__main__":
    unittest.main()
