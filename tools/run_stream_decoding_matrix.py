"""执行当前 JVM 上游的流式解码矩阵，逐行比较 JVM、Rust 和 Python 预期。"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from current_jvm import current_manifest, extract_current
from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_file_options_matrix import ROOT, sha
from run_update_regression import source_digests


def run(output):
    if ROOT != (Path.home() / 'parrot/lang/scheme') or ROOT != Path.cwd():
        raise ValueError("只允许在指定远端运行")
    output = output.resolve()
    output.relative_to(ROOT / "docs/evidence")
    if output.exists():
        raise FileExistsError(output)
    snapshot, reference, jar, artifacts = current_cli(ROOT)
    before = source_digests()
    subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "-p",
                    "parrot-scheme-rust-cli", "--bin", "parrot-scheme-rust"], check=True)
    rust = Path(os.environ["CARGO_TARGET_DIR"]) / "release/parrot-scheme-rust"
    java = Path(os.environ["JAVA_HOME"]) / "bin/java"
    binaries = {str(path): sha(path) for path in (rust, java, jar)}
    results = {}
    with tempfile.TemporaryDirectory(dir=ROOT / ".env") as stage:
        source, manifest = extract_current(stage)
        if manifest != snapshot:
            raise ValueError("参考 CLI 与当前快照不符")
        driver = source / "tools/verify_stream_decoding.py"
        probe = source / "testkit/ports/stream-decoding.sps"
        for name, command in (("jvm", [str(java), "-jar", str(jar)]), ("rust", [str(rust)])):
            target = Path(stage) / name
            process = subprocess.run([sys.executable, "-B", str(driver), "--output", str(target),
                                      "--", *command], capture_output=True, text=True)
            report = json.loads((target / "report.json").read_bytes()) if (target / "report.json").exists() else {}
            rows = json.loads((target / "rows.json").read_bytes()) if (target / "rows.json").exists() else []
            passed = (process.returncode == 0 and report.get("passed") is True
                      and report["driver_sha256"] == sha(driver) and report["probe_sha256"] == sha(probe)
                      and report["command"] == command and len(rows) > 0
                      and len(rows) == report["expected_rows"] == report["observed_rows"] == report["matched"]
                      and all(row["matched"] and row["observed"] == row["expected"] for row in rows))
            results[name] = dict(passed=passed, report=report, rows=rows, driver_error=process.stderr,
                                 stdout=(target / "stdout.txt").read_text(), stderr=(target / "stderr.txt").read_text())
    stable = (source_digests() == before and json.loads(current_manifest().read_bytes()) == snapshot
              and all(sha(Path(p)) == h for p, h in binaries.items())
              and all(sha(ROOT / p) == h for p, h in artifacts.items()))
    success = (stable and all(r["passed"] for r in results.values())
               and results["rust"]["rows"] == results["jvm"]["rows"])
    with output.open("x") as stream:
        json.dump(dict(success=success, tests=len(results["jvm"]["rows"]), execution=context(),
                       source_digests=before, source_unchanged=stable, revision=snapshot["base_commit"],
                       archive_sha256=snapshot["archive_sha256"], reference_sha256=sha(reference),
                       artifacts=artifacts, binaries=binaries, results=results), stream, ensure_ascii=False, indent=2)
    for name, result in results.items():
        print(name, result["report"].get("matched"), "/", result["report"].get("expected_rows"), flush=True)
    return 0 if success else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True)
    sys.exit(run(parser.parse_args().report))
