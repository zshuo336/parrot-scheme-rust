"""在远端独立源码副本中，用 UCD 15.1 输入复验正式 Rust 原语。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from current_jvm import current_manifest
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
UCD_SHA = "cb1c663d053926500cd501229736045752713a066bd75802098598b7a7056177"
INPUT_SHA = "652b8155cd5cab6af50f0b58acd868f54fc559ab2706ed4b22a881bacdbb564a"
NAMES = {"scalar": "Scalar", "casing": "Casing", "normalization": "Normalization", "words": "Words"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--oracle", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or Path.cwd() != ROOT:
        parser.error("请在指定的远端隔离环境中运行")
    report = args.report.resolve()
    if report.parent != ROOT / "docs/evidence" or report.exists():
        parser.error("请指定新的证据文件")
    oracle = args.oracle.resolve(strict=True)
    inputs = oracle / "inputs"
    before = source_digests()
    probe = ROOT / "tools/official_unicode_probe.rs"
    active = current_manifest()
    current = json.loads(active.read_bytes())
    oracle_snapshot = json.loads((oracle / "input.json").read_bytes())
    checks = [name for name in oracle_snapshot["files"] if name.startswith("testkit/unicode/")]
    checks += ["tools/prepare_unicode_checks.py", "tools/ucd_oracles.py", "tools/verify_unicode.sh"]
    if not all(current["files"].get(name) == oracle_snapshot["files"][name] for name in checks):
        raise ValueError("当前上游 Unicode 探针或输入生成器已变更")
    def check_inputs():
        if digest(oracle / "UCD.zip") != UCD_SHA or digest(inputs / "SHA256SUMS") != INPUT_SHA:
            raise ValueError("官方 UCD 或输入集摘要错误")
        subprocess.run(["sha256sum", "--quiet", "-c", "SHA256SUMS"], cwd=inputs, check=True)
    check_inputs()
    counts = json.loads((inputs / "inputs.json").read_bytes())["primitive_checks"]
    expected = {}
    for key, name in NAMES.items():
        line = (inputs / (name + ".expected")).read_text()
        if ((oracle / "jvm-results" / (name + ".stdout")).read_text() != line or
                (oracle / "jvm-results" / (name + ".stderr")).stat().st_size or
                not line.endswith(f"{counts[key]} checks, 0 mismatches\n")):
            raise ValueError("JVM 输出与输入集预期不一致：" + name)
        expected[key] = line.rstrip("\n")
    evidence = dict(execution=context(), revision=current["base_commit"],
                    archive_sha256=current["archive_sha256"], oracle_revision=oracle_snapshot["base_commit"],
                    ucd_sha256=UCD_SHA, input_manifest_sha256=INPUT_SHA,
                    probe_sha256=digest(probe), runner_sha256=digest(Path(__file__)),
                    source_digests=before, counts=counts, expected=expected)
    with tempfile.TemporaryDirectory(prefix="ucd-primitive-", dir=ROOT / ".env") as directory:
        workspace = Path(directory)
        for name in before:
            destination = workspace / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        if source_digests(workspace) != before:
            raise ValueError("隔离副本与根目录的 Rust 输入不一致")
        entry = workspace / "crates/scheme/src/lib.rs"
        with entry.open("a") as out:
            out.write("\n#[cfg(test)]\nmod official_unicode_probe;\n")
        shutil.copyfile(probe, entry.with_name("official_unicode_probe.rs"))
        cmd = ["cargo", "test", "--offline", "--locked", "--manifest-path", str(workspace / "Cargo.toml"),
               "-p", "parrot-scheme-rust", "--lib", "official_unicode_probe::", "--",
               "--nocapture", "--test-threads=1"]
        env = dict(os.environ, SCHEME_UCD_INPUTS=str(inputs), CARGO_TARGET_DIR=str(workspace / "target"),
                   CARGO_PROFILE_TEST_OPT_LEVEL="2", CARGO_PROFILE_TEST_DEBUG="0")
        run = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env)
    check_inputs()
    output = run.stdout.decode(errors="replace")
    observed = {name: value for name, value in expected.items() if output.splitlines().count(value) == 1}
    unchanged = before == source_digests() and json.loads(current_manifest().read_bytes()) == current
    success = run.returncode == 0 and expected == observed and unchanged and "4 passed; 0 failed" in output
    evidence.update(success=success, tests=4, passed=len(observed), primitive_checks=sum(counts.values()),
                    observed=observed, exit_code=run.returncode, command=cmd, source_unchanged=unchanged,
                    log=output, log_sha256=hashlib.sha256(run.stdout).hexdigest())
    with report.open("x") as stream:
        json.dump(evidence, stream, ensure_ascii=False, indent=2)
    print(output[-3000:], flush=True)
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())
