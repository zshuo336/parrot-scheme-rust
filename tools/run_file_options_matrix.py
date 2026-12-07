"""在指定远端用当前上游的 R6RS 文件选项矩阵复验 JVM 和 Rust CLI。"""
import argparse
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


def run(output):
    if Path.cwd() != ROOT or ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise ValueError("只允许在指定远端运行")
    output = output.resolve()
    output.relative_to(ROOT / "docs/evidence")
    if output.exists():
        raise FileExistsError(output)
    snapshot, reference, jar, artifacts = current_cli(ROOT, None)
    before = source_digests()
    subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "-p",
                    "parrot-scheme-rust-cli", "--bin", "parrot-scheme-rust"], check=True)
    rust = Path(os.environ["CARGO_TARGET_DIR"]) / "release/parrot-scheme-rust"
    java = Path(os.environ["JAVA_HOME"]) / "bin/java"
    binaries = {p: sha(p) for p in (rust, java, jar)}
    results = {}
    with tempfile.TemporaryDirectory(dir=ROOT / ".env") as stage:
        source, manifest = extract_current(stage)
        if manifest != snapshot:
            raise ValueError("参考 CLI 与当前快照不符")
        verifier = source / "tools/verify_file_options.py"
        program = source / "testkit/io/file-options.sps"
        for name, command in (("jvm", [str(java), "-jar", str(jar)]), ("rust", [str(rust)])):
            target = Path(stage) / name
            process = subprocess.run([sys.executable, "-B", str(verifier), "--output", str(target),
                                      "--", *command], capture_output=True, text=True)
            record = json.loads((target / "report.json").read_bytes())
            if record["program_sha256"] != sha(program) or record["command"] != command:
                raise ValueError("矩阵实际执行命令或程序与输入不符")
            results[name] = dict(report=record, stdout=(target / "stdout.txt").read_text(),
                                 stderr=(target / "stderr.txt").read_text(), driver_stderr=process.stderr,
                                 driver_exit_code=process.returncode)
        driver_sha = sha(verifier)
    jvm, native = (results[name] for name in ("jvm", "rust"))
    cases = {f"{d}-{i}-{s}" for d in ("input", "output", "duplex") for i in range(8)
             for s in ("missing", "present")}
    passed = all(r["driver_exit_code"] == 0 and r["report"]["passed"] and len(r["report"]["results"]) == len(cases)
                 and {v["file"] for v in r["report"]["results"] if v["passed"]} == cases for r in results.values())
    stable = (source_digests() == before and json.loads(current_manifest().read_bytes()) == snapshot
              and all(sha(p) == h for p, h in binaries.items()) and all(sha(ROOT / p) == h for p, h in artifacts.items()))
    success = passed and stable and jvm["report"]["results"] == native["report"]["results"] and jvm["stdout"] == native["stdout"]
    with output.open("x") as stream:
        json.dump(dict(success=success, tests=len(cases), execution=context(), source_digests=before,
                       source_unchanged=stable, revision=snapshot["base_commit"], archive_sha256=snapshot["archive_sha256"],
                       driver_sha256=driver_sha, reference_sha256=sha(reference), artifacts=artifacts,
                       binaries={str(p): v for p, v in binaries.items()}, results=results), stream, ensure_ascii=False, indent=2)
    print(f"文件选项矩阵，两端各 {len(cases)} 个场景，通过={success}")
    return 0 if success else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", required=True, type=Path)
    sys.exit(run(parser.parse_args().report))
