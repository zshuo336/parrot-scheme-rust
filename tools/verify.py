#!/usr/bin/env python3
"""运行 Rust 质量门禁并保存原始命令结果；不把编译通过等同硬件验收。"""
import datetime
import hashlib
import json
from pathlib import Path
import subprocess
import os
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
COMMANDS = [
    ["cargo", "fmt", "--all", "--", "--check"],
    ["cargo", "clippy", "--offline", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ["python3", "tools/check_rust_contracts.py"],
    ["python3", "tools/run_embedding_probes.py"],
    ["cargo", "test", "--offline", "--locked", "--workspace", "--no-fail-fast"],
    ["cargo", "test", "--offline", "--locked", "-p", "parrot-scheme-rust", "--no-default-features", "--no-fail-fast"],
    *[["cargo", "check", "--offline", "--locked", "-p", "parrot-scheme-rust", "--no-default-features", "--target", target]
      for target in ["thumbv7em-none-eabihf", "wasm32-unknown-unknown", "aarch64-unknown-linux-musl"]],
    ["cargo", "run", "--offline", "--locked", "-p", "parrot-scheme-rust", "--example", "embedded_actor"],
    ["cargo", "build", "--offline", "--locked", "--release", "--workspace"],
]


def sources():
    result = {}
    for directory, dirs, files in os.walk(ROOT):
        dirs[:] = sorted(d for d in dirs if d not in {"target", ".runtime", ".env", ".git"})
        for name in sorted(files):
            p = Path(directory) / name
            if p.suffix in {".rs", ".ss", ".toml", ".lock", ".bin", ".py", ".java"}:
                result[str(p.relative_to(ROOT))] = hashlib.sha256(p.read_bytes()).hexdigest()
    return result


def main():
    before = sources()
    results = []
    for argv in COMMANDS:
        print("执行 " + " ".join(argv), flush=True)
        try:
            run = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True, timeout=900)
            results.append({"command": argv, "exit_code": run.returncode, "stdout": run.stdout, "stderr": run.stderr})
        except subprocess.TimeoutExpired as error:
            results.append({"command": argv, "exit_code": None, "timeout": str(error)})
        print("退出码: " + str(results[-1]["exit_code"]), flush=True)
    report = {"schema_version": 1, "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "execution": context(),
              "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
              "sources": before, "unchanged_during_verification": before == sources(), "checks": results,
              "passed": all(r["exit_code"] == 0 for r in results) and before == sources()}
    destination = ROOT / "docs/evidence/rust-verification.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print(f"通过: {report['passed']}，报告: {destination}")
    for result in results:
        if result["exit_code"] != 0:
            print("失败: " + " ".join(result["command"]) + "，退出码: " + str(result["exit_code"]))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
