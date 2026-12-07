"""当前冻结 JVM 的宿主增量选择与断言核对。"""
import hashlib
import unittest

from run_current_host_junit import additional_host_points


class AdditionalHostMethods(unittest.TestCase):
    def setUp(self):
        self.name = 'ManagedHostExecutionTest#pause'
        self.key = self.name + '/1'
        self.file = 'host-api/src/test/java/ManagedHostExecutionTest.java'
        self.assertion = dict(id=self.key, operation='assertTrue', source='assertTrue(paused)')
        self.method = dict(id=self.name, file=self.file, assertions=[self.assertion])
        self.point = dict(id=self.key, java_file=self.file, operation='assertTrue',
                          java_expression='assertTrue(paused)', rust_test='pause')
        self.contract = dict(points=[self.point])
        self.old = dict(id='ManagedHostExecutionTest#old')
        self.device = dict(java_file='host-api/Device.java', methods={})

    def additions(self, methods):
        return additional_host_points(methods, {self.old['id']}, self.contract, self.device)

    def test_historical_baseline_and_registered_addition(self):
        self.assertEqual(self.additions([self.old]), {})
        self.assertEqual(self.additions([self.method, self.old]),
                         {self.name: {self.key: 'java_executor::pause'}})

    def test_removal_unclassified_addition_or_duplicate_is_rejected(self):
        for methods in ([self.method], [self.old, dict(id='New#test')], [self.old, self.method, self.method]):
            with self.subTest(methods=methods), self.assertRaises(ValueError):
                self.additions(methods)

    def test_changed_expression_or_missing_assertion_is_rejected(self):
        for assertions in ([], [dict(self.assertion, source='assertTrue(other)')],
                           [dict(self.assertion, operation='assertFalse')], [self.assertion, self.assertion]):
            with self.subTest(assertions=assertions), self.assertRaises(ValueError):
                self.additions([self.old, dict(self.method, assertions=assertions)])

    def test_device_classification_is_bound_to_method_source_and_file(self):
        row = dict(id='Device#select', source='void select() {}', file=self.device['java_file'])
        self.device['methods'][row['id']] = dict(sha256=hashlib.sha256(row['source'].encode()).hexdigest())
        self.assertEqual(self.additions([self.old, row]), {})
        for update in (dict(source='void select() { changed(); }'), dict(file='host-api/Other.java')):
            with self.subTest(update=update), self.assertRaises(ValueError):
                self.additions([self.old, dict(row, **update)])


if __name__ == '__main__':
    unittest.main()
