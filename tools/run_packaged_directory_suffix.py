"""在已解包的 Linux 或 AArch64 CLI 上与 JVM 比较真实文件系统的路径后缀行为。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_update_regression import ROOT, source_digests


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def snapshot(tree):
    state = {}
    for path in sorted(tree.rglob("*")):
        name = str(path.relative_to(tree))
        if path.is_symlink():
            state[name] = ["symlink", str(path.readlink())]
        elif path.is_dir():
            state[name] = ["directory"]
        else:
            state[name] = ["file", path.read_bytes().hex()]
    return state


def observe(tree, command, script, *, cycle=False):
    tree.mkdir()
    (tree/"data").write_bytes(b"keep")
    (tree/"target").mkdir()
    (tree/"link").symlink_to("target")
    (tree/"file-link").symlink_to("data")
    (tree/"dangling").symlink_to("missing")
    if cycle:
        (tree/"cycle").symlink_to("cycle")
    (tree/"occupied").mkdir()
    (tree/"occupied/child").write_bytes(b"child")
    before = snapshot(tree)
    proc = subprocess.run([*command, script], cwd=tree, capture_output=True, timeout=45)
    return dict(code=proc.returncode, stdout=proc.stdout.hex(), stderr=proc.stderr.hex(),
                before=before, after=snapshot(tree))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", required=True)
    parser.add_argument("--target", choices=("linux", "arm"), required=True)
    parser.add_argument("--jvm-reference", help="复用已验收的 JUnit 报告及其实际 JAR")
    parser.add_argument("--plain-delete", action="store_true", help="同时检查七种无目录后缀的删除操作")
    parser.add_argument("--nondirectory-prefix", action="store_true", help="同时核对非目录前缀、目录链接及打开错误")
    parser.add_argument("--package-report", type=Path, help="已验收且与当前 Rust 源码一致的归档，使用选定的 JVM 快照")
    parser.add_argument("--historical-reference", action="store_true", help="复现显式选定的旧批次")
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or Path.cwd() != ROOT or not re.fullmatch("[a-z0-9-]+", args.batch):
        parser.error("需要在指定远端以有效的批次名执行")
    base = ROOT/"docs/evidence"
    report = base/f"{args.batch}-{args.target}-directory-paths.json"
    if report.exists():
        parser.error("批次报告已存在")
    arm = args.target == "arm"
    package_report = base/(args.batch + ("-rk3576.json" if arm else "-cli-archive.json"))
    if args.jvm_reference and not args.historical_reference:
        parser.error("--jvm-reference 仅用于显式复现历史证据")
    if args.historical_reference and args.package_report:
        parser.error("旧批次复现按批次名选择归档")
    if args.package_report:
        package_report = args.package_report.resolve(strict=True)
        if package_report.parent != base:
            parser.error("指定归档时须使用项目证据目录和当前 JVM 参考")
    owner = json.loads(package_report.read_bytes())
    sources = source_digests()
    archive = ROOT/owner["archive"]
    archive.resolve(strict=True).relative_to(ROOT/"dist")
    assert owner["success"] and owner["source_unchanged"] and owner["source_digests"] == sources
    assert digest(archive) == owner["archive_sha256"]
    if not args.historical_reference:
        manifest, junit_path, jar, artifacts = current_cli(ROOT)
        blocked_operations = True
    else:
        reference = args.jvm_reference or args.batch+"-junit"
        if not re.fullmatch("[a-z0-9-]+", reference):
            parser.error("JVM 参考名称无效")
        junit_path = base/(reference+".json")
        junit = json.loads(junit_path.read_bytes())
        jar = ROOT/".env/jvm-review"/reference/"scheme-cli.jar"
        assert junit["success"] and junit["source_unchanged"] and junit["java_reference_patch"]["directory_suffix_delta"]
        if args.nondirectory_prefix:
            assert junit["java_reference_patch"]["nondirectory_prefix_delta"]
        blocked_operations = "blocked_file_operations_delta" in junit["java_reference_patch"]
        assert any(s["exit_code"] == 0 and "-Dcli.jar="+str(jar) in s["command"] for s in junit["steps"])
    jar_sha = digest(jar)

    # 同一棵文件树分别在两个进程中创建，其中包括悬空链接和非空目录。
    cases = [
        ("lookup", '(map file-exists? (list "" "data//" "file-link/" "link/" "dangling/" "target//"))', "(#f #f #f #t #f #t)", None),
        ("regular-open", '(filename (lambda () (open-input-file "data//")))', '"data//"', None),
        ("regular-truncate", '(filename (lambda () (open-file-output-port "data//" (file-options no-fail))))', '"data//"', None),
        ("regular-update", '(filename (lambda () (open-file-input/output-port "data//" (file-options no-create))))', '"data//"', None),
        ("regular-remove", '(filename (lambda () (delete-file "data//")))', '"data//"', None),
        ("missing-create", '(filename (lambda () (open-output-file "new/")))', '"new/"', None),
        ("empty-create", '(filename (lambda () (open-output-file "")))', '""', None),
        ("directory-open", '(filename (lambda () (open-input-file "target/")))', '"target/"', None),
        ("linked-directory-remove", '(filename (lambda () (delete-file "link/")))', '"link/"', None),
        ("nonempty-directory-remove", '(filename (lambda () (delete-file "occupied/")))', '"occupied/"', None),
        ("directory-remove", '(begin (delete-file "target//") (file-exists? "link/"))', "#f", "target"),
    ]
    if args.plain_delete:
        for path, removed in (("target", True), ("occupied", False), ("data", True),
                              ("link", True), ("file-link", True), ("dangling", True), ("missing", False)):
            expression = (f'(guard (c ((i/o-filename-error? c) (i/o-error-filename c))) '
                          f'(delete-file "{path}") (file-exists? "{path}"))')
            cases.append(("plain-"+path, expression, "#f" if removed else f'"{path}"', path if removed else None))
    if args.nondirectory_prefix:
        for prefix in ("data", "file-link"):
            for label, suffix in (("child", "/child"), ("deep", "/child/grandchild"), ("dot", "/."),
                                  ("parent", "/../"), ("sibling", "/../data")):
                cases.append((f"prefix-{prefix}-{label}", f'(file-exists? "{prefix}{suffix}")', "#f", None))
        cases.extend([
            ("prefix-directory-link", '(file-exists? "link/../data")', "#t", None),
            ("prefix-open-condition", '(guard (c ((i/o-file-does-not-exist-error? c) (quote missing)) '
             '((i/o-filename-error? c) (i/o-error-filename c))) (open-input-file "data/child/") #f)',
             "missing" if blocked_operations else '"data/child/"', None),
        ])
        if blocked_operations:
            operations = {
                "input": "(open-input-file p)",
                "output": "(open-file-output-port p (file-options no-create))",
                "duplex": "(open-file-input/output-port p (file-options no-create))",
                "delete": "(delete-file p)",
            }
            paths = {"child": "data/child", "parent": "data/../data",
                     "linked": "file-link/child/grandchild", "cycle": "cycle/child"}
            for label, path in paths.items():
                for operation, form in operations.items():
                    expression = (f'(let ((p "{path}")) (guard (c ((i/o-filename-error? c) '
                                  f'(list (i/o-file-does-not-exist-error? c) (i/o-error-filename c)))) '
                                  f'{form} (quote opened)))')
                    missing = "#f" if label == "cycle" else "#t"
                    cases.append((f"blocked-{label}-{operation}", expression, f'({missing} "{path}")', None))
    executable = "bin/parrot-scheme-rust"
    member_name = "rk3576-language/"+executable if arm else executable
    elf_sha = owner["manifest"]["files"][executable] if arm else owner["binary_sha256"]
    emulator = ROOT/".env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static"
    results = []
    with tempfile.TemporaryDirectory(dir=ROOT/".env") as temp:
        folder = Path(temp)
        with tarfile.open(archive) as package:
            entry = package.getmember(member_name)
            assert entry.isfile()
            package.extract(entry, folder, filter="data")
        cli = folder/member_name
        assert digest(cli) == elf_sha
        for name, expression, expected, removed in cases:
            script = folder/(name+".ss")
            script.write_text('(import (rnrs))\n(define (filename thunk) (guard (c ((i/o-filename-error? c) (i/o-error-filename c))) (thunk) #f))\n(write '+expression+') (newline)\n')
            cycle = name.startswith("blocked-cycle-")
            java = observe(folder/(name+"-jvm"), ["java","-jar",jar], script, cycle=cycle)
            rust = observe(folder/(name+"-rust"), [emulator,"-cpu","cortex-a72",cli] if arm else [cli], script, cycle=cycle)
            wanted = java["before"].copy()
            if removed is not None:
                del wanted[removed]
            passed = java == rust and java["code"] == 0 and not java["stderr"] and java["after"] == wanted
            passed = passed and java["stdout"] == (expected+"\n").encode().hex()
            results.append(dict(name=name, passed=passed, program=script.read_text(), expected=expected,
                                expected_after=wanted, java=java, rust=rust))
    unchanged = source_digests() == sources and digest(jar) == jar_sha and digest(archive) == owner["archive_sha256"]
    success = unchanged and all(row["passed"] for row in results)
    record = dict(success=success,tests=len(results),cases=results,source_digests=sources,source_unchanged=unchanged,
                  archive_sha256=owner["archive_sha256"],package_report_sha256=digest(package_report),
                  binary_sha256=elf_sha,junit_sha256=digest(junit_path),jar_sha256=jar_sha,
                  target=args.target,emulator_sha256=digest(emulator) if arm else None,tool_sha256=digest(Path(__file__)),
                  execution=context(),scope="解包 CLI 与 JVM JAR 在独立工作目录执行，并逐项核对流、普通文件字节、目录项及符号链接目标。")
    if not args.historical_reference:
        assert current_cli(ROOT)[3] == artifacts
        record["jvm_archive_sha256"] = manifest["archive_sha256"]
    with report.open("x") as out:
        json.dump(record,out,ensure_ascii=False,indent=2)
    print(json.dumps({r["name"]:r["passed"] for r in results}), flush=True)
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())
