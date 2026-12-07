"""在独立进程中逐项对照当前冻结 JVM 的公开程序与 Rust 发布 CLI。"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from current_jvm import current_manifest, extract_current
from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(public, output):
    if ROOT != (Path.home() / 'parrot/lang/scheme') or Path.cwd() != ROOT:
        raise ValueError("请通过指定远端的隔离环境执行")
    public = public.resolve(strict=True)
    output = output.resolve()
    output.relative_to(ROOT / "docs/evidence")
    if output.exists():
        raise FileExistsError(output)
    snapshot, reference, jar, dependencies = current_cli(ROOT, None)
    rust_source = source_digests()
    subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "-p",
                    "parrot-scheme-rust-cli", "--bin", "parrot-scheme-rust"], check=True)
    binary = Path(os.environ["CARGO_TARGET_DIR"]) / "release/parrot-scheme-rust"
    paths = [binary, jar, reference, public, current_manifest(), Path(os.environ["JAVA_HOME"]) / "bin/java"]
    before = {str(p): sha(p) for p in paths}
    recorded = json.loads(public.read_bytes())
    if (recorded["jar_sha256"] != before[str(jar)] or recorded["java_sha256"] != before[str(paths[-1])]
            or not recorded["passed"]):
        raise ValueError("公开程序报告未通过或使用了另一份 JVM 制品")
    with tempfile.TemporaryDirectory(dir=ROOT / ".env") as stage:
        source, manifest = extract_current(stage)
        if manifest != snapshot:
            raise ValueError("当前 JAR 与源码快照不符")
        sys.path.insert(0, str(source / "tools"))
        from run_r6rs_differential import execute, load_cases
        cases = {}
        owners = {}
        assets = {p.relative_to(source).as_posix(): sha(p) for p in sorted((source/"testkit/r6rs").glob("*.json"))}
        if not assets or assets != recorded["assets"]:
            raise ValueError("公开程序资产与 JVM 报告不同")
        for name in assets:
            for case in load_cases(source / name):
                key = case["id"]
                if key in cases and any(cases[key][field] != case[field] for field in ("program","stdout")):
                    raise ValueError(f"同名程序发生冲突 {key}")
                cases[key] = case
                owners.setdefault(key, []).append(name)
        rows = {row["id"]: row for row in recorded["results"]}
        if rows.keys() != cases.keys() or len(rows) != len(recorded["results"]):
            raise ValueError("JVM 报告遗漏或重复登记程序")

        def exercise(case):
            key = case["id"]
            jvm = rows[key]
            with tempfile.TemporaryDirectory(dir=stage) as work:
                path = Path(work) / "program.ss"
                path.write_bytes(case["program"].encode())
                oracle = jvm["actual"]
                if not (sha(path) == jvm["program_sha256"] and jvm["passed"] and jvm["sources"] == owners[key]
                        and oracle["stdout"] == jvm["expected"] == case["stdout"] and oracle["stderr"] == ""
                        and oracle["exit_code"] == 0 and oracle["limit"] is None and oracle["utf8_valid"]
                        and oracle["stdout_sha256"] == hashlib.sha256(oracle["stdout"].encode()).hexdigest()):
                    raise ValueError(f"JVM 来源或结果不符 {key}")
                actual = execute([str(binary), str(path)], work, timeout=30)
            fields = ("exit_code", "limit", "utf8_valid", "stdout", "stderr", "stdout_sha256")
            return dict(id=key, program_sha256=jvm["program_sha256"], sections=case["sections"],
                        jvm=oracle, rust=actual, passed=all(oracle[k] == actual[k] for k in fields))

        with ThreadPoolExecutor(max_workers=4) as pool:
            results = list(pool.map(exercise, cases.values()))
    stable = (source_digests() == rust_source and all(sha(Path(p)) == h for p,h in before.items())
              and all(sha(ROOT/p) == h for p,h in dependencies.items()))
    passed = sum(row["passed"] for row in results)
    success = stable and 0 < passed == len(results)
    with output.open("x") as stream:
        json.dump(dict(success=success, tests=len(results), passed=passed, source_unchanged=stable, assets=assets,
                       archive_sha256=snapshot["archive_sha256"], revision=snapshot["base_commit"],
                       source_digests=rust_source, execution=context(), inputs=before, results=results), stream,
                  ensure_ascii=False, indent=2)
    print(f"Rust/JVM 公开 CLI 程序 {passed}/{len(results)}。")
    return 0 if success else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--public", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    sys.exit(verify(args.public, args.report))
