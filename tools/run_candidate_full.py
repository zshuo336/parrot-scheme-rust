"""在指定远端按冻结的用例变化清单重放工作区全量验收。"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from evidence_context import context
from run_update_regression import source_digests


ROOT = (Path.home() / 'parrot/lang/scheme')
PROFILES = {
    "full-std": ["test", "--workspace", "--no-fail-fast"],
    "full-nostd": ["test", "--workspace", "--exclude", "parrot-scheme-rust-cli",
                   "--no-default-features", "--no-fail-fast"],
    "clippy": ["clippy", "-p", "parrot-scheme-rust", "--all-targets", "--", "-D", "warnings"],
    "cortex": ["check", "-p", "parrot-scheme-rust", "--no-default-features",
               "--target", "thumbv7em-none-eabihf"],
}
RUN = re.compile(r"^\s*Running (.+) \(.*?/([^/()]+)-[a-f0-9]+\)$")
TOTAL = re.compile(r"^test result: ok\. (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def suites(log):
    results = {}
    target = None
    for line in log.splitlines():
        header = RUN.match(line)
        doc = line.strip().startswith("Doc-tests ")
        if header or doc:
            key = f"{header[1]} @ {header[2]}" if header else line.strip()
            if target is not None or key in results:
                raise ValueError(f"测试目标重复或缺少汇总行：{key}")
            target = key
            results[key] = Counter()
        elif line.startswith("test result:"):
            total = TOTAL.match(line)
            if target is None or not total or sum(results[target].values()) != int(total[1]):
                raise ValueError(f"测试目标 {target} 的通过明细与汇总不符：{line}")
            target = None
        elif line.startswith("test ") and line.endswith(" ... ok"):
            if target is None:
                raise ValueError(f"通过记录缺少测试目标：{line}")
            results[target][line[5:-7]] += 1
    if target is not None or not results:
        raise ValueError("测试日志不完整")
    return results


def expected_suites(baseline, inventory, profile):
    expected = suites(baseline["logs"][profile])
    for names in expected.values():
        for old, new in inventory["relocated_doctests"].items():
            if old in names:
                names[new] += names.pop(old)
    for row in inventory.get("replaced", []):
        if profile in row["profiles"]:
            names = expected[row["target"]]
            if names[row["old"]] != 1 or names[row["name"]] or not row["reason"]:
                raise ValueError(f"测试替换与历史报告不符：{row['old']}")
            names[row["name"]] = names.pop(row["old"])
    for row in inventory["added"]:
        if profile in row["profiles"]:
            expected[row["target"]][row["name"]] += 1
    count = sum(sum(names.values()) for names in expected.values())
    if count != inventory["expected_counts"][profile]:
        raise ValueError(f"{profile} 的清单与预期计数不符")
    return expected


def compare(expected, observed):
    issues = {}
    for target in sorted(expected.keys() | observed.keys()):
        want, got = expected.get(target, Counter()), observed.get(target, Counter())
        if target not in expected or target not in observed or want != got:
            issues[target] = dict(expected_target=target in expected, ran_target=target in observed,
                                  missing=dict(want-got), unexpected=dict(got-want))
    return issues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate")
    parser.add_argument("--batch", help="复验时使用新批次编号，保留原始结果")
    args = parser.parse_args()
    batch = args.batch or args.candidate
    if not all(re.fullmatch("[a-z0-9-]+", key) for key in (batch, args.candidate)):
        parser.error("无效的批次编号")
    if Path.cwd() != ROOT or Path(__file__).resolve().parents[1] != ROOT:
        parser.error("请在指定远端项目目录执行")
    if os.environ.get("CARGO_HOME") != str(ROOT / ".env/cargo"):
        parser.error("请使用 tools/env-run.sh 启动")
    evidence = ROOT / "docs/evidence"
    manifest = ROOT / ".runtime" / args.candidate / "language.json"
    inventory_path = evidence / (args.candidate + "-test-inventory.json")
    inventory = json.loads(inventory_path.read_bytes())
    prior = ROOT / inventory["base_report"]
    if (sha(prior) != inventory["base_report_sha256"] or inventory["removed"] or
            sha(manifest) != inventory["language_manifest_sha256"]):
        raise ValueError("历史报告、源码清单或用例变化与冻结输入不符")
    baseline = json.loads(prior.read_bytes())
    before = source_digests()
    if not baseline["success"] or before != json.loads(manifest.read_bytes()):
        raise ValueError("历史回归未通过或当前源码与冻结候选不符")
    expected = {p: expected_suites(baseline, inventory, p) for p in ("full-std", "full-nostd")}
    work = ROOT / ".env" / (batch + "-full-logs")
    output = evidence / (batch + "-full.json")
    if output.exists():
        parser.error("报告已存在，请使用新的复验批次")
    work.mkdir()
    env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_PROFILE_TEST_DEBUG="0",
               CARGO_TERM_COLOR="never", CARGO_TARGET_DIR=str(ROOT / ".env/symbol-regression-20261203-r01-target"))
    report = dict(success=False, execution=context(), source_digests=before, counts={}, logs={},
                  exit_codes={}, commands={}, mismatches={}, tests=0, inventory_sha256=sha(inventory_path),
                  prior_sha256=inventory["base_report_sha256"], harness_sha256=sha(Path(__file__)))
    try:
        for name, (action, *flags) in PROFILES.items():
            command = ["cargo", action, "--offline", "--locked", *flags]
            report["commands"][name] = command
            raw = work / (name + ".log")
            with raw.open("xb") as stream:
                rc = subprocess.run(command, env=env, stdout=stream, stderr=subprocess.STDOUT).returncode
            report["exit_codes"][name] = rc
            log = raw.read_text(errors="replace")
            report["logs"][name] = log
            if rc:
                raise ValueError(f"{name} 退出码 {rc}，详见 {raw}")
            if name in expected:
                actual = suites(log)
                issues = compare(expected[name], actual)
                if issues:
                    report["mismatches"][name] = issues
                    raise ValueError(f"{name} 有 {len(issues)} 个测试目标与清单不符")
                count = sum(sum(names.values()) for names in actual.values())
                report["counts"][name] = count
                report["tests"] += count
            print(name, report["counts"].get(name, "通过"), flush=True)
        report["success"] = True
    except (OSError, ValueError) as err:
        report["error"] = str(err)
        print(err, file=sys.stderr)
    finally:
        report["source_unchanged"] = before == source_digests()
        report["success"] &= report["source_unchanged"]
        with output.open("x") as f:
            json.dump(report, f, ensure_ascii=False)
    return 0 if report["success"] else 1


if __name__ == "__main__":
    sys.exit(main())
