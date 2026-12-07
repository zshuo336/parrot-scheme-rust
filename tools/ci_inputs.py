"""在指定远端从 Git 对象核对提交的 CI 输入。"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess


ROOT = (Path.home() / 'parrot/lang/scheme')
INPUTS = ("crates", "tools", "adapters", "compat", "patches", "examples", ".github/workflows",
          "docs/reference", "docs/SOURCE-SDK.md", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
          "rustfmt.toml", "NOTICE", "LICENSE-APACHE", "LICENSE-BOOST", "LICENSE-MIT")


def compare(work, checkout, commit):
    if not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", commit):
        raise ValueError("需要完整 Git 提交摘要")
    def git(*args):
        return subprocess.check_output(["git", "-C", str(checkout), *args])
    if git("rev-parse", "--verify", commit + "^{commit}").decode().strip() != commit:
        raise ValueError("Git 提交不匹配")
    algorithm = git("rev-parse", "--show-object-format").decode().strip()
    expected = {}
    for record in git("ls-tree", "-r", "-z", commit, "--", *INPUTS).split(b"\0"):
        if not record:
            continue
        header, name = record.split(b"\t", 1)
        mode, kind, oid = header.decode().split()
        if kind != "blob" or mode not in ("100644", "100755"):
            raise ValueError("CI 输入须为普通文件 " + os.fsdecode(name))
        expected[os.fsdecode(name)] = (oid, mode == "100755")
    actual = {}
    for relative in INPUTS:
        start = work / relative
        if start.is_symlink():
            raise ValueError("CI 输入目录不能是符号链接 " + relative)
        paths = start.rglob("*") if start.is_dir() else (start,)
        for path in paths:
            name = path.relative_to(work)
            if "__pycache__" in name.parts or "target" in name.parts or path.suffix == ".pyc":
                continue
            if path.is_symlink():
                raise ValueError("CI 输入不能是符号链接 " + str(name))
            if not path.is_file():
                continue
            content = path.read_bytes()
            blob = hashlib.new(algorithm, b"blob " + str(len(content)).encode() + b"\0")
            blob.update(content)
            actual[str(name)] = (blob.hexdigest(), bool(path.stat().st_mode & 0o100))
    mismatches = sorted(k for k in expected.keys() | actual.keys() if actual.get(k) != expected.get(k))
    if mismatches or not expected:
        raise ValueError(f"远端输入与提交相差 {len(mismatches)} 项 " + ", ".join(mismatches[:8]))
    return len(expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("commit")
    args = parser.parse_args()
    if Path.cwd() != ROOT:
        parser.error("仅允许在指定远端项目目录运行")
    print(f"已核对 {compare(ROOT, args.checkout, args.commit)} 个提交输入")
