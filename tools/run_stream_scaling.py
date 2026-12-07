"""流式 Reader 的公开入口内存、回调与时间曲线。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import tarfile
from evidence_context import context
from run_async_signature_review import sources

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

root = (Path.home() / 'parrot/lang/scheme')
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--sdk", required=True)
parser.add_argument("--batch", required=True)
args = parser.parse_args()
if Path.cwd() != root or not all(re.fullmatch("[a-z0-9-]+", s) for s in (args.sdk, args.batch)):
    parser.error("需要指定远端和有效的批次编号")
sdk_report = root/"docs/evidence"/(args.sdk+".json")
output = root/"docs/evidence"/(args.batch+".json")
if output.exists():
    parser.error("报告已存在")
sdk = json.loads(sdk_report.read_bytes())
archive = root/sdk["archive"]
fixed = sdk["source_digests"]
assert sdk["success"] and sdk["source_unchanged"] and digest(archive) == sdk["archive_sha256"]
work = root/".env"/args.batch
work.mkdir()
with tarfile.open(archive) as tar:
    tar.extractall(work, filter="data")
kit = work/"parrot-scheme-sdk"
assert sources(kit) == fixed
probe = Path(__file__).with_name("StreamReaderScaling.rs")
harness = {p.name: digest(p) for p in (Path(__file__), probe)}
env = dict(os.environ, CARGO_HOME=str(work/"empty-cache"))
sizes = [4096, 8192, 16384, 32768]
shapes = ["comment", "symbol", "sequence"]
steps, curves, failures = [], [], []

def run(command):
    p = subprocess.run(list(map(str, command)), cwd=kit, env=env,
                       capture_output=True, text=True, timeout=360)
    steps.append(dict(command=p.args, stdout=p.stdout, stderr=p.stderr, exit_code=p.returncode))
    p.check_returncode()
    return p.stdout

try:
    for cfg in ("std", "nostd"):
        target = work/cfg
        env["CARGO_TARGET_DIR"] = str(target)
        run(["cargo", "build", "--locked", "--offline", "--release", "-p", "parrot-scheme-rust",
             *(["--no-default-features"] if cfg == "nostd" else [])])
        folder = target/"release"
        lib = folder / "libparrot_scheme_rust.rlib"
        binary = work / ("reader-scaling-" + cfg)
        run(["rustc", "--edition=2024", "-O", probe, "--extern", "parrot_scheme_rust="+str(lib),
             "-L", "dependency="+str(folder/"deps"), "-o", binary])
        for shape in shapes:
            samples = {n:[] for n in sizes}
            for trial in range(5):
                for n in sizes if trial % 2 == 0 else reversed(sizes):
                    fields = run([binary, shape, str(n)]).strip().split("\t")
                    assert fields[:2] == [shape,str(n)]
                    datums, taken, peeks, peak, nanos = map(int, fields[2:])
                    samples[n].append(dict(datums=datums, taken=taken, peeks=peeks, peak=peak, nanos=nanos))
            base, end = samples[sizes[0]][0], samples[sizes[-1]][0]
            for n, rows in samples.items():
                if any(r["peeks"] > 8*r["taken"]+16 for r in rows):
                    failures.append((cfg,shape,n,"输入回调次数"))
            if shape in ("comment", "sequence"):
                if max(r["peak"] for rows in samples.values() for r in rows) > base["peak"] + 512:
                    failures.append((cfg,shape,"固定活动数据堆峰值"))
            elif end["peak"] > base["peak"] * 9:
                failures.append((cfg,shape,"长标识符的堆峰值"))
            medians = [median(r["nanos"] for r in samples[n]) for n in sizes]
            if medians[-1] > 16*medians[0]:
                failures.append((cfg,shape,"八倍输入的运行时间超过十六倍"))
            curves.append(dict(configuration=cfg,shape=shape,samples=samples,median_nanos=medians,
                               library_sha256=digest(lib),binary_sha256=digest(binary),
                               first_peak=base["peak"],last_peak=end["peak"]))
except (AssertionError, subprocess.SubprocessError, OSError, ValueError) as err:
    failures.append(repr(err))
unchanged = (fixed == sources(kit) and digest(archive) == sdk["archive_sha256"]
             and harness == {p.name: digest(p) for p in (Path(__file__), probe)})
passed = unchanged and len(curves)==6 and not failures
detail = (f"流式 Reader 已测 {len(curves)}/6 条曲线。每条含四种输入规模，各在独立进程实测五次，"
          "比较输入回调、位置、峰值内存与中位耗时。" + ("各项通过。" if passed else f"待复核 {len(failures)} 处。"))
report = dict(success=passed, execution=context(), scope=detail, tests=len(curves)*len(sizes)*5,
              source_unchanged=unchanged, source_digests=fixed, archive_sha256=sdk["archive_sha256"],
              sdk_report_sha256=digest(sdk_report), harness=harness, curves=curves,
              failures=failures, steps=steps)
with output.open("x") as stream:
    json.dump(report, stream, ensure_ascii=False, indent=2)
print(detail)
raise SystemExit(0 if passed else 1)
