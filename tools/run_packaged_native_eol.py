"""将解包后实际 CLI 的标准流与冻结 JVM 的宿主行尾字节逐一比较。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

from evidence_context import context
from run_update_regression import ROOT, source_digests


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", required=True)
    parser.add_argument("--target", choices=["linux", "arm"], required=True)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme') or Path.cwd() != ROOT or not re.fullmatch("[a-z0-9-]+", args.batch):
        parser.error("需要在指定远端使用有效的批次名")
    base = ROOT/"docs/evidence"
    arm = args.target == "arm"
    tag = "rk3576" if arm else "cli-archive"
    report_path = base/f"{args.batch}-{args.target}-eol.json"
    if report_path.exists():
        parser.error("报告编号已使用")
    owner = json.loads((base/f"{args.batch}-{tag}.json").read_bytes())
    archive = ROOT/owner["archive"]
    archive.resolve(strict=True).relative_to(ROOT/"dist")
    fixed = source_digests()
    assert owner["success"] and owner["source_digests"] == fixed and digest(archive) == owner["archive_sha256"]
    oracle_dir = ROOT/"docs/progress/evidence"/(args.batch+"-oracle")
    receipt = json.loads((oracle_dir/"report.json").read_bytes())
    oracle = json.loads((oracle_dir/"raw.json").read_bytes())["jvm"]
    assert receipt["passed"] and receipt["source_sha256"] == digest(oracle_dir/"raw.json")
    assert set(oracle["cases"]) == {"lf","cr","crlf","nel","crnel","ls","empty","unknown"}
    name = "bin/parrot-scheme-rust"
    member_name = "rk3576-language/"+name if arm else name
    binary_sha = owner["manifest"]["files"][name] if arm else owner["binary_sha256"]
    prefix = [str(ROOT/".env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static")] if arm else []
    results = {}
    with tempfile.TemporaryDirectory(dir=ROOT/".env") as directory:
        extracted = Path(directory)
        with tarfile.open(archive) as package:
            entry = package.getmember(member_name)
            assert entry.isfile()
            package.extract(entry, extracted, filter="data")
        cli = extracted/member_name
        assert digest(cli) == binary_sha
        script = extracted/"host-eol.ss"
        script.write_text(oracle["program"], encoding="utf-8")
        for label, case in oracle["cases"].items():
            run = subprocess.run([*prefix, cli, script], cwd=extracted, capture_output=True,
                                 env=dict(os.environ, PARROT_SCHEME_LINE_SEPARATOR=case["separator"]), timeout=30)
            obs = dict(code=run.returncode, stdout=run.stdout.hex(), stderr=run.stderr.hex())
            obs["passed"] = all(obs[k] == case[k] for k in ("code","stdout","stderr"))
            results[label] = obs
    unchanged = fixed == source_digests()
    passed = unchanged and all(r["passed"] for r in results.values())
    report = dict(success=passed, tests=len(results), target=args.target, execution=context(),
                  source_digests=fixed, source_unchanged=unchanged, archive_sha256=owner["archive_sha256"],
                  binary_sha256=binary_sha, oracle_sha256=receipt["source_sha256"], results=results,
                  emulator_sha256=digest(Path(prefix[0])) if arm else None, tool_sha256=digest(Path(__file__)))
    with report_path.open("x") as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
    print(report_path, sum(r["passed"] for r in results.values()), "/", len(results))
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
