"""全量共享语料的增删、工作目录、显式期望与历史行为回归。"""
import hashlib
import unittest

from compat import bind_corpus, index_cases, matches_case


class CorpusTest(unittest.TestCase):
    def setUp(self):
        self.result = dict(output="ok", values=["7"], error=None, exit_status=None)
        self.cases = index_cases([dict(id="old", program="7", file_workspace=True),
                                  dict(id="new", program="8", stdout="ok")])
        self.previous = dict(total=1, passed=1, failed=0, unchanged_during_verification=True,
                             isolated_cases=["old"], cases=[dict(self.cases["old"], java=self.result,
                                                                 rust=self.result, passed=True)])
        self.additions = {"new": dict(program_sha256=hashlib.sha256(b"8").hexdigest(), expect=self.result)}

    def bind(self):
        return bind_corpus(self.cases, self.previous, self.additions)

    def test_both_generations_use_full_outcomes(self):
        expected = self.bind()
        self.assertEqual(expected, {"old": self.result, "new": self.result})
        for c in self.cases.values():
            self.assertTrue(matches_case(c, self.result, self.result, expected))
            for field, value in dict(output="other", values=[], error="error", exit_status=0).items():
                with self.subTest(identity=c["id"], field=field):
                    changed = dict(self.result, **{field: value})
                    self.assertFalse(matches_case(c, changed, changed, expected))
                    self.assertFalse(matches_case(c, self.result, changed, expected))

    def test_duplicate_identity(self):
        with self.assertRaisesRegex(ValueError, "ID 重复"):
            index_cases([self.cases["old"], self.cases["old"]])

    def test_missing_historical_case(self):
        del self.cases["old"]
        with self.assertRaisesRegex(ValueError, "增删"):
            self.bind()

    def test_unregistered_addition(self):
        self.additions.clear()
        with self.assertRaisesRegex(ValueError, "增删"):
            self.bind()

    def test_workspace_isolation(self):
        del self.cases["old"]["file_workspace"]
        with self.assertRaisesRegex(ValueError, "隔离"):
            self.bind()

    def test_changed_program(self):
        for identity in self.cases:
            with self.subTest(identity=identity):
                original = self.cases[identity]["program"]
                self.cases[identity]["program"] = "changed"
                with self.assertRaisesRegex(ValueError, "程序"):
                    self.bind()
                self.cases[identity]["program"] = original

    def test_changed_stdout(self):
        self.cases["new"]["stdout"] = "changed"
        with self.assertRaisesRegex(ValueError, "显式期望"):
            self.bind()

    def test_revision_binds_original_program_previous_result_and_new_expectation(self):
        changed = dict(self.result, values=["9"])
        revision = dict(program_sha256=hashlib.sha256(b"7").hexdigest(), before=self.result, expect=changed)
        cases = dict(self.cases, old=dict(self.cases["old"], expect=changed))
        self.assertEqual(bind_corpus(cases, self.previous, self.additions, {"old": revision})["old"], changed)
        for key, item in [("old", dict(revision, before=changed)), ("old", dict(revision, program_sha256="")),
                          ("other", revision)]:
            with self.subTest(key=key, item=item), self.assertRaises(ValueError):
                bind_corpus(cases, self.previous, self.additions, {key:item})

    def test_historical_report_integrity(self):
        self.previous["unchanged_during_verification"] = False
        with self.assertRaisesRegex(ValueError, "历史对照批次不完整"):
            self.bind()


if __name__ == "__main__":
    unittest.main()
