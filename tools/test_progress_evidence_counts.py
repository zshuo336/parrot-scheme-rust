"""验证进度登记的计数与原始执行结果一致。"""
import unittest
from progress_evidence import differential_passed, full_regression_passed


class ReceiptCountsTests(unittest.TestCase):
    regression = dict(passed=2, failed=0, ignored=0, filtered=0, exit_code=0, source_unchanged=True)
    differential = dict(total=2, passed=2, failed=0, unchanged_during_verification=True)

    def test_legacy_regression_without_optional_total(self):
        self.assertTrue(full_regression_passed(self.regression))

    def test_explicit_total_matches_all_tests(self):
        self.assertTrue(full_regression_passed(dict(self.regression, tests=2, success=True)))

    def test_empty_or_inconsistent_regressions(self):
        for change in [dict(passed=0), dict(tests=3), dict(success=False), dict(filtered=1),
                       dict(ignored=1), dict(failed=1), dict(exit_code=1), dict(source_unchanged=False),
                       dict(passed=True), dict(tests=True), dict(failed=False)]:
            with self.subTest(change=change):
                self.assertFalse(full_regression_passed(dict(self.regression, **change)))

    def test_legacy_differential_without_case_array(self):
        self.assertTrue(differential_passed(self.differential))

    def test_explicit_case_list_is_complete(self):
        self.assertTrue(differential_passed(dict(self.differential, cases=[dict(passed=True)] * 2)))

    def test_differential_requires_all_expected_results(self):
        for change in [dict(total=0, passed=0), dict(passed=1), dict(passed=True), dict(failed=1),
                       dict(unchanged_during_verification=False), dict(success=False), dict(cases=[]),
                       dict(cases=None), dict(cases=[dict(passed=True), dict(passed=False)]),
                       dict(cases=[dict(passed=True), {}])]:
            with self.subTest(change=change):
                self.assertFalse(differential_passed(dict(self.differential, **change)))


if __name__ == '__main__':
    unittest.main()
