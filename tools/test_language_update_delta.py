import unittest

from audit_language_update_delta import method_changes


class LanguageUpdateMethods(unittest.TestCase):
    def setUp(self):
        self.old = {"stable": {"file": "A.java", "source": "s", "line": 1},
                    "edited": {"file": "A.java", "source": "e"},
                    "retired": {"file": "B.java", "source": "r"}}
        self.new = {"stable": {"file": "A.java", "source": "s", "line": 12},
                    "edited": {"file": "A.java", "source": "e2"},
                    "added": {"file": "B.java", "source": "a"}}
        self.manifest = {"rust_methods": {"added": "test_new"},
                         "changed_methods": {"edited": "test_edit"},
                         "removed_methods": ["retired"], "additional_junit_methods": 0}

    def test_relocations_keep_the_same_method(self):
        self.assertEqual(method_changes(self.old, self.new, self.manifest),
                         {"added": "test_new", "edited": "test_edit"})

    def test_rejects_unregistered_method_edit(self):
        self.new["stable"]["source"] = "changed"
        with self.assertRaisesRegex(ValueError, "修改方法"):
            method_changes(self.old, self.new, self.manifest)

    def test_rejects_missing_retirement_and_spurious_addition(self):
        self.manifest["removed_methods"] = []
        with self.assertRaisesRegex(ValueError, "移除方法"):
            method_changes(self.old, self.new, self.manifest)
        self.manifest["rust_methods"]["extra"] = "other"
        with self.assertRaisesRegex(ValueError, "新增方法"):
            method_changes(self.old, self.new, self.manifest)

    def test_rejects_incorrect_net_count(self):
        self.manifest["additional_junit_methods"] = 1
        with self.assertRaisesRegex(ValueError, "净增长"):
            method_changes(self.old, self.new, self.manifest)
