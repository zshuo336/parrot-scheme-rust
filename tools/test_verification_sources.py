#!/usr/bin/env python3
"""验证工程输入集合不被许可归档的输出文件污染。"""
import argparse
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import verify

ROOT = Path(__file__).resolve().parents[1]


class InputTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=ROOT / '.env')
        self.root = Path(self.temporary.name)

    def tearDown(self):
        self.temporary.cleanup()

    def write(self, name, content='input'):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)

    def sources(self):
        with patch.object(verify, 'ROOT', self.root):
            return verify.sources()

    def test_build_and_tool_inputs_are_kept(self):
        names = ['crates/scheme/src/lib.rs', 'crates/cli/Cargo.toml', 'Cargo.lock',
                 'tools/tool.py', 'compat/contracts/fixture.rs', 'docs/reference/Oracle.java',
                 'crates/scheme/tests/fixtures/bytevector-order.tsv', 'examples/tail-sum.scm',
                 'examples/libraries/counter.sls', 'compat/shared-examples.json',
                 'docs/SOURCE-SDK.md', 'tools/build_source_sdk.sh']
        for name in names:
            self.write(name)
        self.assertEqual(set(self.sources()), set(names))

    def test_license_inventory_creation_does_not_change_candidate(self):
        self.write('crates/scheme/src/lib.rs')
        before = self.sources()
        for name in ['docs/licenses/new/sources/Complex.java', 'docs/licenses/new/sources/input.rs']:
            self.write(name)
        self.assertEqual(self.sources(), before)

    def test_real_source_change_changes_candidate(self):
        self.write('crates/scheme/src/lib.rs')
        before = self.sources()
        self.write('crates/scheme/src/lib.rs', 'changed')
        self.assertNotEqual(self.sources(), before)

    def test_existing_generated_and_external_directories_stay_excluded(self):
        for name in ['.env/generated.rs', '.runtime/oracle.java', '.git/fixture.py', 'target/input.rs']:
            self.write(name)
        self.assertEqual(self.sources(), {})


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(InputTests))
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    with report.open('x') as stream:
        json.dump({'schema_version': 1, 'success': result.wasSuccessful(), 'tests': result.testsRun,
                   'passed': result.testsRun - len(result.errors) - len(result.failures),
                   'scope': '四项工程输入集合正反例，保留语言、工具、合同及参考源码，排除许可输出和已有隔离目录；真实源码变化仍改变候选身份。'}, stream, ensure_ascii=False, indent=2)
    return 0 if result.wasSuccessful() else 1


if __name__ == '__main__':
    raise SystemExit(main())
