#!/usr/bin/env python3
"""校验许可候选的篡改拒绝；测试只改项目.env里的独立副本。"""
import argparse
import copy
import json
from pathlib import Path
import shutil
import tempfile
import unittest

import parrot_license_candidate as candidate_tools

ROOT = Path(__file__).resolve().parents[1]


class CandidateTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=ROOT / '.env/parrot-licensed', prefix='tamper-test-')
        self.work = Path(self.temporary.name)
        self.source = self.work / 'source'
        shutil.copytree(ROOT / self.baseline['source_directory'], self.source)
        self.candidate = copy.deepcopy(self.baseline)
        self.candidate['source_directory'] = self.source.relative_to(ROOT).as_posix()
        self.path = self.work / 'candidate.json'
        self.save()

    def tearDown(self):
        self.temporary.cleanup()

    def save(self):
        self.path.write_text(json.dumps(self.candidate))

    def rejected(self):
        with self.assertRaises(ValueError):
            candidate_tools.validate(self.path)

    def test_unchanged_candidate_is_accepted(self):
        self.assertEqual(candidate_tools.validate(self.path), self.candidate)

    def test_unknown_file_is_rejected(self):
        (self.source / 'extra-file').write_text('extra')
        self.rejected()

    def test_rehashed_unknown_file_is_still_rejected(self):
        (self.source / 'extra-file').write_text('extra')
        self.candidate['effective_files'] = candidate_tools.file_digests(self.source)
        self.save()
        self.rejected()

    def test_rehashed_nonlicense_package_change_is_rejected(self):
        manifest = self.source / 'crates/parrot/Cargo.toml'
        manifest.write_text(manifest.read_text().replace('version = "0.1.0"', 'version = "9.9.9"', 1))
        self.candidate['effective_files'] = candidate_tools.file_digests(self.source)
        self.save()
        self.rejected()

    def test_rehashed_license_body_change_is_rejected(self):
        (self.source / 'crates/parrot/LICENSE-AGPL-3.0').write_text('altered license')
        self.candidate['effective_files'] = candidate_tools.file_digests(self.source)
        self.save()
        self.rejected()

    def test_false_success_is_rejected(self):
        self.candidate['success'] = False
        self.save()
        self.rejected()

    def test_wrong_policy_digest_is_rejected(self):
        self.candidate['policy_sha256'] = '0' * 64
        self.save()
        self.rejected()

    def test_wrong_patch_digest_is_rejected(self):
        self.candidate['patch_sha256'] = '0' * 64
        self.save()
        self.rejected()

    def test_external_source_directory_is_rejected(self):
        self.candidate['source_directory'] = self.baseline['source_directory']
        self.save()
        self.rejected()

    def test_symlink_in_source_is_rejected(self):
        (self.source / 'external-link').symlink_to(ROOT / 'Cargo.toml')
        self.rejected()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--candidate', required=True, type=Path)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    CandidateTests.baseline = candidate_tools.validate(ROOT / args.candidate)
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CandidateTests)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    with report.open('x') as stream:
        json.dump({'schema_version': 1, 'success': result.wasSuccessful(), 'tests': result.testsRun,
                   'passed': result.testsRun - len(result.errors) - len(result.failures),
                   'errors': [name.id() for name, _ in result.errors],
                   'failures': [name.id() for name, _ in result.failures],
                   'candidate_sha256': candidate_tools.digest(ROOT / args.candidate),
                   'tool_sha256': candidate_tools.digest(ROOT / 'tools/parrot_license_candidate.py'),
                   'scope': '独立许可候选十项接受/拒绝测试，覆盖额外文件、重新计算摘要的越权修改、非许可字段、正文、策略/补丁摘要、外部路径和符号链接。冻结来源及原候选不写入。'}, stream, ensure_ascii=False, indent=2)
    return 0 if result.wasSuccessful() else 1


if __name__ == '__main__':
    raise SystemExit(main())
