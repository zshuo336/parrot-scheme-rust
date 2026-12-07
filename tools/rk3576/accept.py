"""用交付包中的固定探针重放 JVM 语料并保存逐例观察。"""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import platform
import socket
import subprocess
import tempfile
import time


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def device_text(path):
    try:
        return Path(path).read_text(errors="replace").replace("\0", " ").strip()
    except OSError:
        return ""


def run_suite(kit, qemu, report):
    manifest = json.loads((kit/"manifest.json").read_text())
    for name, expected in manifest["files"].items():
        member = (kit/name).resolve(strict=True)
        member.relative_to(kit)
        if sha(member) != expected:
            raise ValueError("制品摘要不符 " + name)
    compatible = device_text("/proc/device-tree/compatible").split()
    if qemu is None and (platform.system() != "Linux" or platform.machine() != "aarch64"
                         or "rockchip,rk3576" not in compatible):
        raise ValueError("原生验收需要 Linux AArch64 和 rockchip,rk3576 设备树")
    runner = [str(qemu.resolve(strict=True)), "-cpu", "cortex-a72"] if qemu else []
    report.update(
        candidate=manifest["candidate"], target=manifest["target"], manifest_sha256=sha(kit/"manifest.json"),
        corpus_reference=manifest["corpus_reference"], jvm_reference_sha256=manifest["jvm_reference_sha256"],
        environment="QEMU 用户态" if qemu else "RK3576 Linux 原生",
        hostname=socket.gethostname(), kernel=platform.release(), machine=platform.machine(),
        model=device_text("/proc/device-tree/model"), compatible=compatible,
        os_release=device_text("/etc/os-release"), memory=device_text("/proc/meminfo").splitlines()[:1],
        emulator_sha256=sha(qemu) if qemu else None)
    cases = json.loads((kit/"cases.json").read_text())
    if not cases or len(cases) != manifest["case_count"] or len({c["id"] for c in cases}) != len(cases):
        raise ValueError("语料清单不完整或有重复编号")
    report.update(planned_tests=len(cases), tests=0, passed_tests=0, failed_tests=0, unexecuted_tests=len(cases))
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        def launch(binary, arguments, cwd=tmp):
            started = time.monotonic_ns()
            try:
                result = subprocess.run([*runner, str(kit/"bin"/binary), *arguments],
                                        cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True, timeout=60)
            except subprocess.TimeoutExpired as error:
                return dict(exit_code=None, timed_out=True, stdout=(error.stdout or b"").decode("utf-8", "replace"),
                            stderr=(error.stderr or b"").decode("utf-8", "replace"), elapsed_ns=time.monotonic_ns()-started)
            return dict(exit_code=result.returncode, stdout=result.stdout.decode("utf-8"),
                        stderr=result.stderr.decode("utf-8"), elapsed_ns=time.monotonic_ns()-started)
        report["cli"] = launch("parrot-scheme-rust", ["-e", "(+ 40 2)"])
        cli = report["cli"]
        if cli["exit_code"] != 0 or cli["stdout"] != "42\n" or cli["stderr"]:
            raise ValueError("目标 CLI 启动检查失败")
        source = tmp/"case.ss"
        for case in cases:
            source.write_bytes(case["program"].encode("utf-8"))
            with tempfile.TemporaryDirectory(dir=tmp) as cwd:
                obs = launch("scheme-probe", [str(source)], cwd)
            passed = obs["exit_code"] == 0 and not obs["stderr"] and obs["stdout"] == case["expected"]
            report["cases"].append(dict(id=case["id"], passed=passed, **obs))
            report["tests"] += 1
            report["passed_tests" if passed else "failed_tests"] += 1
            report["unexecuted_tests"] -= 1
    return report["tests"] == len(cases) and all(c["passed"] for c in report["cases"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--qemu", type=Path, help="以指定的 QEMU 用户态程序执行软件预验收")
    args = parser.parse_args()
    report = dict(success=False, cases=[], tests=0,
                  timestamp=datetime.datetime.now(datetime.timezone.utc).isoformat())
    with args.report.open("x", encoding="utf-8") as stream:
        try:
            report["success"] = run_suite(Path(__file__).resolve().parent, args.qemu, report)
        except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
            report["error"] = str(error)
        json.dump(report, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: report.get(k) for k in ("success", "environment", "tests", "error")}, ensure_ascii=False))
    return 0 if report["success"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
