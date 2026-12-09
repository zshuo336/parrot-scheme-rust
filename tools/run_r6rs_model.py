"""用同一份 R6RS 附录 A 模型程序核对 Rust、当前 JVM 和 Chez。"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from current_jvm import ROOT, current_manifest, extract_current
from jvm_cli_artifacts import current_cli, review_receipt
from run_update_regression import source_digests

SUITES = {"values": 188, "dynamic-wind": 24}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def full_coverage(directory, summary, cases):
    coverage = directory / "coverage.json"
    if sha(coverage) != summary["coverage_sha256"]:
        raise ValueError("逐行清单与模型报告的摘要不同")
    rows = json.loads(coverage.read_bytes())
    by_status = {status: [row for row in rows if row["status"] == status]
                 for status in ("scored", "unspecified", "diverges")}
    scored = {row["line"] for row in by_status["scored"]}
    counts = {key: len(group) for key, group in by_status.items()}
    if (len(rows) != len({row["line"] for row in rows}) or len(rows) != 338
            or len({row["group"] for row in rows}) != 13
            or counts != summary["source_counts"] or counts != {"scored": 315, "unspecified": 22, "diverges": 1}
            or scored != {case["line"] for case in cases}
            or [row["line"] for row in by_status["diverges"]] != [1077]
            or any(not row["outcomes"] for row in by_status["unspecified"])):
        raise ValueError("附录 A 的官方源行与实际执行程序不符")
    return rows


def run_suite(name, expected_count, upstream, archive, chez, jar, rust, output):
    from run_r6rs_differential import execute

    directory = output / name
    subprocess.run(
        [sys.executable, "-B", upstream / "verify_r6rs_model.py",
         "--suite", name, "--archive", archive, "--chez-runtime", chez,
         "--jar", jar, "--output", directory], check=True,
    )
    summary = json.loads((directory / "report.json").read_bytes())
    cases = []
    for report in sorted(directory.glob("*/report.json"), key=lambda p: int(p.parent.name)):
        case = json.loads(report.read_bytes())
        program = report.with_name("program.ss")
        if sha(program) != case["program_sha256"] or case["line"] != int(report.parent.name):
            raise ValueError("模型程序或行号与 JVM 记录不同")
        result = execute([str(rust), str(program)], report.parent, timeout=30)
        allowed = case["expected"] if isinstance(case["expected"], list) else [case["expected"]]
        result["matched"] = (result["exit_code"] == 0 and result["limit"] is None
                             and result["utf8_valid"] and not result["stderr"]
                             and result["stdout"] in {value + "\n" for value in allowed})
        result["same_jvm_stdout"] = result["stdout"] == case["runs"]["jvm"]["stdout"]
        case["runs"]["rust"] = result
        cases.append(case)
    summary["mismatches"]["rust"] = [case["line"] for case in cases if not case["runs"]["rust"]["matched"]]
    summary["rust_jvm_differences"] = [case["line"] for case in cases
                                       if not case["runs"]["rust"]["same_jvm_stdout"]]
    unspecified = directory / "unspecified.json"
    unknown = json.loads(unspecified.read_bytes()) if unspecified.exists() else []
    passed = (not summary["rust_jvm_differences"] and summary["passed"] and summary["cases"] == len(cases) == expected_count
              and len(unknown) == (2 if name in {"letrec", "multiple-values"} else 0)
              and (name != "multiple-values" or [row["line"] for row in unknown] == [1001, 1010])
              and not summary["mismatches"]["rust"]
              and all(not case["runs"]["jvm"]["stderr"] for case in cases))
    result = {"success": passed, "summary": summary, "cases": cases, "unspecified": unknown}
    if name == "all":
        result["coverage"] = full_coverage(directory, summary, cases)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", action="append", choices=(*SUITES, "letrec", "exceptions", "multiple-values", "all"),
                        help="限制本次核验的模型组，可重复指定。默认逐行执行完整清单，较早快照执行各专题组。")
    parser.add_argument("--archive", required=True, type=Path, help="官方模型归档，摘要由冻结的 JVM 脚本核验")
    parser.add_argument("--chez-runtime", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path, help="新建逐项结果目录")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    archive = args.archive.resolve(strict=True)
    chez = args.chez_runtime.resolve(strict=True)
    # JUnit 原件中的 JAR 与依赖路径属于远端共享的隔离工具链。
    build_root = Path(os.environ["JAVA_HOME"]).parent.parent
    manifest = current_manifest()
    identity, _, jar, artifacts = current_cli(build_root, review_receipt(build_root, manifest, "original"))
    sources = source_digests(ROOT)
    subprocess.run(["cargo", "build", "--offline", "--locked", "-p", "parrot-scheme-rust-cli"],
                   cwd=ROOT, check=True)
    rust = Path(os.environ["CARGO_TARGET_DIR"]) / "debug/parrot-scheme-rust"
    binary_hash = sha(rust)
    with tempfile.TemporaryDirectory(dir=output) as temp:
        tree, snapshot = extract_current(temp)
        if snapshot != identity:
            raise ValueError("JVM 制品与模型工具使用的源码不同")
        upstream = tree / "tools"
        sys.path.insert(0, str(upstream))
        available = dict(SUITES)
        if (upstream / "reference_r6rs_letrec.ss").is_file():
            available["letrec"] = 24
        if (upstream / "reference_r6rs_exceptions.ss").is_file():
            available["exceptions"] = 40
        if (upstream / "reference_r6rs_multiple_values.ss").is_file():
            available["multiple-values"] = 35
        if (upstream / "reference_r6rs_store.ss").is_file():
            available["all"] = 315
        selected = dict.fromkeys(args.suite or (["all"] if "all" in available else available))
        missing = selected.keys() - available.keys()
        if missing:
            parser.error("当前快照缺少模型组 " + ", ".join(sorted(missing)))
        with ThreadPoolExecutor(max_workers=len(selected)) as pool:
            jobs = {name: pool.submit(run_suite, name, available[name], upstream, archive, chez, jar, rust, output)
                    for name in selected}
            results = {name: job.result() for name, job in jobs.items()}
    passed = all(suite["success"] for suite in results.values())
    unchanged = (sha(rust) == binary_hash and sources == source_digests(ROOT)
                 and all(sha(build_root / name) == digest for name, digest in artifacts.items()))
    report = {"success": passed and unchanged, "tests": sum(len(s["cases"]) for s in results.values()),
              "suites": results, "source_digests": sources, "rust_sha256": binary_hash,
              "jvm_artifacts": artifacts, "jvm_commit": snapshot["base_commit"],
              "jvm_archive_sha256": snapshot["archive_sha256"], "model_archive_sha256": sha(archive),
              "source_unchanged": unchanged}
    (output / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    return 0 if report["success"] else 1


if __name__ == "__main__":
    sys.exit(main())
