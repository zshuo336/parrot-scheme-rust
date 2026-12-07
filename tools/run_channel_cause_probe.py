"""在独立 SDK 副本上执行通道错误原因的分配拒绝探针。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import signal
import subprocess
import tarfile
import tempfile

from evidence_context import context
from run_update_regression import source_digests


ROOT = (Path.home() / 'parrot/lang/scheme')
PROBE = Path(".runtime/channel-cause-20261203-r01/probe.rs")
PROBE_SHA256 = "bb6fe54bfce47db24f21e0a3ad88dcc170070bb3e2d0ca57033f8a6434a5544d"
PROBES = {
    "original": (PROBE, PROBE_SHA256),
    "identity": (Path(".runtime/channel-cause-identity-20261204-r01/probe.rs"),
                 "96988e822b34e0dae1e2cd2ea06e9ee06f1df323cf18976cbef49e35b78f71b9"),
}
PROBE_FILE = Path("crates/scheme/tests/channel_cause_probe.rs")
METHOD = "channel_cause_after_successful_message"
MESSAGES = {"io": "Owned channel operation failed", "fatal": "Native operation panicked"}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def classify(row):
    hits = row["stderr"].splitlines().count("CHANNEL_CAUSE_DENIED")
    size = row["requested_size"]
    if row["exit_code"] == -signal.SIGABRT and row["mode"] != "calibrate" and hits == 1:
        if f"memory allocation of {size} bytes failed" in row["stderr"].splitlines():
            return "allocator-abort", None
    returns = re.findall(r"^CHANNEL_CAUSE_RETURN (\d+) (\d+) (\d+)$", row["stderr"], re.M)
    result_lines = [line for line in row["stdout"].splitlines() if line.startswith("test ")]
    summary = r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;(?: finished in [0-9.]+s)?"
    if (row["exit_code"] != 0 or len(returns) != 1 or len(result_lines) != 2
            or result_lines[0] != f"test {METHOD} ... ok" or not re.fullmatch(summary, result_lines[1])):
        return "unclassified", None
    first, second, denied = map(int, returns[0])
    if first == len(MESSAGES[row["kind"]]) and second > 0:
        if row["mode"] == "calibrate" and hits == denied == 0:
            return "calibrated", second
        refusals_match = (denied == 1 if row["mode"] == "once" else row["mode"] == "persistent" and denied > 0)
        if second == size and hits == 1 and refusals_match:
            return "recovered", None
    return "unclassified", None


def no_core():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def sample(binary, kit, env, kind, mode, size):
    argv = [binary, "--exact", METHOD, "--nocapture", "--test-threads=1"]
    row = dict(kind=kind, mode=mode, requested_size=size)
    try:
        proc = subprocess.run(argv, cwd=kit, env=dict(env, CAUSE_KIND=kind, CAUSE_MODE=mode,
                              CAUSE_SIZE=str(size)), capture_output=True, text=True,
                              timeout=90, preexec_fn=no_core)
        row.update(exit_code=proc.returncode, stdout=proc.stdout, stderr=proc.stderr)
        row["outcome"], row["calibrated_size"] = classify(row)
    except subprocess.TimeoutExpired as exc:
        row.update(exit_code=None, stdout=(exc.stdout or b"").decode(errors="replace"),
                   stderr=(exc.stderr or b"").decode(errors="replace"), outcome="timeout", calibrated_size=None)
    print(kind, mode, row["outcome"], flush=True)
    return row


def restore_candidate(root, candidate, directory, files):
    proof_path = candidate / "reconstruction.json"
    manifest = candidate / "language.json"
    proof = json.loads(proof_path.read_bytes())
    base = (root / proof["base_archive"]).resolve()
    base.relative_to(root / "dist")
    overlays = []
    if "parent_overlay" in proof or "parent_overlay_sha256" in proof:
        parent = (root / proof["parent_overlay"]).resolve()
        parent.relative_to(root / ".runtime")
        overlays.append((parent, proof["parent_overlay_sha256"]))
    if proof.get("source_kind") == "sdk":
        if overlays or "overlay_sha256" in proof:
            raise ValueError("完整 SDK 输入包含额外的增量")
    else:
        overlays.append((candidate / "candidate-overlay.tar.gz", proof["overlay_sha256"]))
    files.update({base: proof["base_sha256"], manifest: proof["language_manifest_sha256"],
                  proof_path: sha(proof_path)})
    files.update(overlays)
    if any(sha(p) != value for p, value in files.items()):
        raise ValueError("候选归档或清单摘要不符")
    expected = json.loads(manifest.read_bytes())
    kit = directory / "parrot-scheme-sdk"
    with tarfile.open(base) as archive:
        archive.extractall(directory, filter="data")
    for overlay, _ in overlays:
        with tarfile.open(overlay) as archive:
            archive.extractall(kit, members=(m for m in archive if m.name in expected), filter="data")
    if source_digests(kit) != expected:
        raise ValueError("还原的语言文件与候选清单不符")
    return kit, expected


def verify(root, candidate, directory, record, probe_kind):
    probe, expected_probe_sha = PROBES[probe_kind]
    files = {root / probe: expected_probe_sha, Path(__file__).resolve(): sha(Path(__file__))}
    for helper in ("tools/evidence_context.py", "tools/run_update_regression.py"):
        files[root / helper] = sha(root / helper)
    try:
        kit, expected = restore_candidate(root, candidate, directory, files)
    finally:
        record["inputs"] = {str(p.relative_to(root)): value for p, value in files.items()}
    source = kit / PROBE_FILE
    with source.open("xb") as stream:
        stream.write((root / probe).read_bytes())
    env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_PROFILE_TEST_DEBUG="0",
               CARGO_TARGET_DIR=str(directory / "target"))
    cmd = ["cargo", "test", "--offline", "--locked", "-p", "parrot-scheme-rust", "--test",
           PROBE_FILE.stem, "--no-run", "--message-format=json"]
    build = subprocess.run(cmd, cwd=kit, env=env, capture_output=True, text=True, timeout=1800)
    record["build"] = dict(command=cmd, exit_code=build.returncode, stderr=build.stderr, stdout=build.stdout)
    build.check_returncode()
    messages = [json.loads(line) for line in build.stdout.splitlines()]
    binary, = [Path(m["executable"]) for m in messages if m.get("reason") == "compiler-artifact"
               and m["target"]["name"] == PROBE_FILE.stem and m.get("executable")]
    record["binary_sha256"] = sha(binary)
    for kind in MESSAGES:
        calibration = sample(binary, kit, env, kind, "calibrate", 0)
        record["rows"].append(calibration)
        if calibration["outcome"] == "calibrated":
            for mode in ("once", "persistent"):
                record["rows"].append(sample(binary, kit, env, kind, mode, calibration["calibrated_size"]))
    after = source_digests(kit)
    record["unchanged"] = (after.pop(str(PROBE_FILE), None) == expected_probe_sha and after == expected
                           and sha(binary) == record["binary_sha256"]
                           and all(sha(p) == value for p, value in files.items()))
    record["success"] = (record["unchanged"] and len(record["rows"]) == 6 and
                         all(r["outcome"] in ("calibrated", "recovered") for r in record["rows"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, help=".runtime 下含完整重建清单的批次目录名")
    parser.add_argument("--probe", choices=PROBES, default="original", help="按固定摘要选择探针")
    parser.add_argument("--report", required=True, help="docs/evidence 下新的 JSON 文件名")
    args = parser.parse_args()
    if Path.cwd() != ROOT:
        parser.error("仅允许指定远端的隔离工作区")
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]+", args.candidate) or not re.fullmatch(r"[\w-]+\.json", args.report):
        parser.error("候选或报告名称无效")
    candidate = (ROOT / ".runtime" / args.candidate).resolve()
    candidate.relative_to(ROOT / ".runtime")
    record = dict(candidate=args.candidate, probe=args.probe, execution=context(), success=False, rows=[])
    with (ROOT / "docs/evidence" / args.report).open("x") as out:
        try:
            with tempfile.TemporaryDirectory(dir=ROOT / ".env", prefix="channel-cause-") as directory:
                verify(ROOT, candidate, Path(directory), record, args.probe)
        except Exception as exc:
            record["error"] = repr(exc)
        finally:
            json.dump(record, out, ensure_ascii=False, indent=2)
            out.write("\n")
    return 0 if record["success"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
