#!/usr/bin/env python3
"""运行 Rust 质量门禁并保存原始命令结果；不把编译通过等同硬件验收。"""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import subprocess
import os
import tempfile
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
COMMANDS = [
    ["cargo", "fmt", "--all", "--", "--check"],
    ["cargo", "clippy", "--offline", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ["cargo", "clippy", "--offline", "--locked", "-p", "parrot-scheme-rust", "-p", "parrot-scheme-host-metadata", "--lib",
     "--no-default-features", "--", "-D", "warnings"],
    ["python3", "tools/test_verification_sources.py", "--report",
     "docs/evidence/verification-inputs-{verification-id}.json"],
    ["python3", "tools/test_progress_evidence_selection.py", "--report",
     "docs/evidence/evidence-selection-{verification-id}.json"],
    ["python3", "tools/test_java_build_isolation.py", "--report",
     "docs/evidence/java-build-isolation-{verification-id}.json"],
    *[["python3", "tools/" + tool, *flags, "--report",
       "docs/evidence/" + name + "-{verification-id}.json"]
      for name, tool, flags in [
          ("root-allocation-gate", "run_root_allocation_review.py", ["--persistent"]),
          ("root-allocation-nostd-gate", "run_root_allocation_review.py", ["--no-default-features", "--persistent"]),
          ("root-concurrency-gate", "run_root_concurrency_review.py", []),
          ("root-concurrency-nostd-gate", "run_root_concurrency_review.py", ["--no-default-features"]),
          ("port-growth-gate", "run_port_growth_review.py", ["--persistent"]),
          ("port-growth-nostd-gate", "run_port_growth_review.py", ["--no-default-features", "--persistent"]),
      ]],
    ["python3", "tools/check_rust_contracts.py"],
    ["python3", "tools/run_embedding_probes.py"],
    ["cargo", "test", "--offline", "--locked", "--workspace", "--no-fail-fast"],
    ["cargo", "test", "--offline", "--locked", "-p", "parrot-scheme-rust", "-p", "parrot-scheme-host-metadata", "--no-default-features", "--no-fail-fast"],
    *[["cargo", "check", "--offline", "--locked", "-p", "parrot-scheme-rust", "-p", "parrot-scheme-host-metadata", "--no-default-features", "--target", target]
      for target in ["thumbv7em-none-eabihf", "wasm32-unknown-unknown", "aarch64-unknown-linux-musl"]],
    ["cargo", "run", "--offline", "--locked", "-p", "parrot-scheme-rust", "--example", "embedded_actor"],
    ["cargo", "build", "--offline", "--locked", "--release", "--workspace"],
    *[["env", "RUSTUP_TOOLCHAIN=1.85.0",
       "CARGO_TARGET_DIR=" + str(ROOT / ".env/target-msrv-1.85"), "cargo", *arguments]
      for arguments in [
          ["check", "--offline", "--locked", "--workspace", "--all-targets"],
          ["test", "--offline", "--locked", "--workspace", "--no-fail-fast"],
          ["test", "--offline", "--locked", "-p", "parrot-scheme-rust", "-p", "parrot-scheme-host-metadata",
           "--no-default-features", "--no-fail-fast"],
      ]],
]


def sources():
    result = {}
    for directory, dirs, files in os.walk(ROOT):
        dirs[:] = sorted(d for d in dirs if d not in {"target", ".runtime", ".env", ".git"})
        # Inventories copy upstream source as license material, not build input.
        if Path(directory) == ROOT / "docs":
            dirs[:] = [d for d in dirs if d != "licenses"]
        for name in sorted(files):
            p = Path(directory) / name
            relative = p.relative_to(ROOT)
            sdk_input = (relative.as_posix() in {"compat/shared-examples.json", "docs/SOURCE-SDK.md",
                                                "tools/build_source_sdk.sh"} or
                         relative.parts[0] == "examples" and p.suffix in {".scm", ".sls"})
            if sdk_input or p.suffix in {".rs", ".ss", ".toml", ".lock", ".bin", ".py", ".java"} or relative.parts[0] == "crates":
                result[str(p.relative_to(ROOT))] = hashlib.sha256(p.read_bytes()).hexdigest()
    return result


def write_report(destination, report, *, replace):
    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=destination.parent,
                                         prefix=destination.name + ".", delete=False) as stream:
            temporary = Path(stream.name)
            json.dump(report, stream, ensure_ascii=False, indent=2)
            stream.write("\n")
        if replace:
            os.replace(temporary, destination)
        else:
            os.link(temporary, destination)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="保存为独立验收报告，已有报告保留")
    args = parser.parse_args()
    if args.report is None:
        destination = ROOT / "docs/evidence/rust-verification.json"
    else:
        destination = (ROOT / args.report).resolve()
        if destination.parent != (ROOT / "docs/evidence").resolve() or destination.suffix != ".json":
            parser.error("独立工程报告须放在 docs/evidence 并使用 .json 扩展名")
        if destination.exists():
            parser.error("独立报告已存在")
    before = sources()
    candidate = hashlib.sha256(json.dumps(before, sort_keys=True).encode()).hexdigest()
    verification_id = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S") + "-" + str(os.getpid())
    target = ROOT / ".env" / "target-verification" / candidate
    environment = dict(os.environ, CARGO_TARGET_DIR=str(target / "stable"))
    results = []
    for argv in COMMANDS:
        argv = ["CARGO_TARGET_DIR=" + str(target / "msrv-1.85")
                if part.startswith("CARGO_TARGET_DIR=") else part.replace("{verification-id}", verification_id)
                for part in argv]
        print("执行 " + " ".join(argv), flush=True)
        try:
            run = subprocess.run(argv, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=900)
            results.append({"command": argv, "exit_code": run.returncode, "stdout": run.stdout, "stderr": run.stderr})
        except subprocess.TimeoutExpired as error:
            results.append({"command": argv, "exit_code": None, "timeout": str(error)})
        print("退出码: " + str(results[-1]["exit_code"]), flush=True)
        if results[-1]["exit_code"] != 0:
            for name in ["stdout", "stderr"]:
                if results[-1].get(name):
                    print(name + ":\n" + results[-1][name][-6000:], flush=True)
    report = {"schema_version": 1, "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "execution": context(),
              "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
              "candidate_sha256": candidate, "candidate_target_root": str(target),
              "verification_id": verification_id,
              "sources": before, "unchanged_during_verification": before == sources(), "checks": results,
              "passed": all(r["exit_code"] == 0 for r in results) and before == sources()}
    write_report(destination, report, replace=args.report is None)
    print(f"通过: {report['passed']}，报告: {destination}")
    for result in results:
        if result["exit_code"] != 0:
            print("失败: " + " ".join(result["command"]) + "，退出码: " + str(result["exit_code"]))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
