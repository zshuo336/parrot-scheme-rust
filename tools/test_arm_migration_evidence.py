import unittest

from run_arm_emulation import migration_names
from run_java_tests import generated_cases


class ArmMigrationEvidence(unittest.TestCase):
    def setUp(self):
        self.names = {"java_0001_current", "java_0002_kept"}
        self.points = {
            "success": True, "source_unchanged": True, "archive_sha256": "a" * 64, "tests": 2,
            "assertions": [
                {"id": "A#current/1", "rust_tests": ["java_0001_current"]},
                {"id": "A#kept/1", "rust_tests": ["java_0002_kept", "java_other", "unit::gc"]},
            ],
        }

    def test_current_assertions_include_named_manual_tests(self):
        self.assertEqual(migration_names(self.points, self.names), self.names | {"java_other"})

    def test_matching_total_with_replaced_method_is_rejected(self):
        with self.assertRaises(ValueError):
            migration_names(self.points, {"java_0001_obsolete", "java_0002_kept"})

    def test_duplicate_assertion_id_is_rejected(self):
        self.points["assertions"][1]["id"] = "A#current/1"
        with self.assertRaises(ValueError):
            migration_names(self.points, self.names)

    def test_frozen_migration_requires_each_case_to_pass(self):
        cases = [{"rust_test": name, "status": "通过"} for name in self.names]
        report = dict(source_unchanged=True, all_java_assertions_passed=True, execution_complete=True, cases=cases)
        self.assertEqual(migration_names(report, self.names), self.names)
        cases[0]["status"] = "执行不完整"
        with self.assertRaises(ValueError):
            migration_names(report, self.names)

    def test_catalog_replacement_retains_the_retired_assertion_id(self):
        new = "java_0000_suite_new_1"
        change = {"removed_methods": ["Suite#old"], "rust_methods": {"Suite#new": new}}
        cases, retired = generated_cases([{"id":"Suite#old/1"}], [new], [change])
        self.assertEqual(cases, [("Suite#new/1",new)])
        self.assertEqual(retired, {"Suite#old/1":"Suite#new/1"})

    def test_unregistered_name_at_the_same_index_is_rejected(self):
        with self.assertRaises(ValueError):
            generated_cases([{"id":"Suite#old/1"}], ["java_0000_suite_other_1"], [])


if __name__ == "__main__":
    unittest.main()
