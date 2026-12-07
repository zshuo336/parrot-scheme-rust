"""专用远端 CI 的提交身份和并发报告回归。"""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from ci_inputs import ROOT, compare
from verify import write_report


class CiInputsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(dir=ROOT / ".env")
        self.addCleanup(self.tmp.cleanup)
        self.work = Path(self.tmp.name) / "work"
        self.git = Path(self.tmp.name) / "checkout"
        self.source = self.work / "crates/a/src/lib.rs"
        self.source.parent.mkdir(parents=True)
        self.source.write_text("pub fn answer() -> i32 { 42 }\n")
        shutil.copytree(self.work, self.git)
        git = ["git", "-C", str(self.git)]
        subprocess.run(git + ["init", "-q"], check=True)
        subprocess.run(git + ["add", "crates"], check=True)
        subprocess.run(git + ["-c", "user.email=ci@localhost", "-c", "user.name=CI",
                              "-c", "commit.gpgsign=false", "commit", "-qm", "fixture"], check=True)
        self.commit = subprocess.check_output(git + ["rev-parse", "HEAD"], text=True).strip()

    def compare(self):
        return compare(self.work, self.git, self.commit)

    def test_exact_git_objects(self):
        self.assertEqual(self.compare(), 1)
        (self.git / "crates/a/src/lib.rs").write_text("uncommitted")
        self.assertEqual(self.compare(), 1)

    def test_changed_input(self):
        self.source.write_text("changed")
        with self.assertRaisesRegex(ValueError, "lib.rs"):
            self.compare()

    def test_missing_input(self):
        self.source.unlink()
        with self.assertRaisesRegex(ValueError, "lib.rs"):
            self.compare()

    def test_extra_input(self):
        self.source.with_name("added.rs").touch()
        with self.assertRaisesRegex(ValueError, "added.rs"):
            self.compare()

    def test_executable_mode(self):
        self.source.chmod(0o755)
        with self.assertRaisesRegex(ValueError, "lib.rs"):
            self.compare()

    def test_input_link(self):
        self.source.rename(self.source.with_suffix(".real"))
        self.source.symlink_to("lib.real")
        with self.assertRaisesRegex(ValueError, "符号链接"):
            self.compare()

    def test_concurrent_named_report(self):
        path = Path(self.tmp.name) / "report.json"
        def publish(value):
            try:
                write_report(path, value, replace=False)
                return True
            except FileExistsError:
                return False
        with ThreadPoolExecutor(2) as pool:
            winners = list(pool.map(publish, [0, 1]))
        self.assertEqual(sum(winners), 1)
        self.assertEqual(json.loads(path.read_bytes()), winners.index(True))
        self.assertEqual(list(path.parent.glob("report.json.*")), [])

    def test_default_report_allows_replacement(self):
        path = Path(self.tmp.name) / "report.json"
        write_report(path, "first", replace=True)
        write_report(path, "second", replace=True)
        self.assertEqual(json.loads(path.read_bytes()), "second")


if __name__ == "__main__":
    if Path.cwd() != ROOT:
        raise SystemExit("只允许在指定远端测试")
    unittest.main()
