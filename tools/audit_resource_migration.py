"""在指定远端把 JVM 资源与深控制流断言关联到同一 SDK 的已执行测试。"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

from evidence_context import context


ROOT = (Path.home() / 'parrot/lang/scheme')
CLASSES = {"ResourceBudgetTest", "WorkBudgetTest", "ControlDepthTest", "CompilationResourceTest",
           "NumberResourceTest", "ReaderToolBudgetTest"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def audit(batch):
    evidence = ROOT / "docs/evidence"
    inputs = {}

    def verified(key):
        report = evidence / (key + ".json")
        archived = ROOT / "docs/progress/evidence" / key
        receipt = json.loads((archived / "report.json").read_bytes())
        actual = digest(report)
        if not (receipt["passed"] and receipt["source_sha256"] == actual == digest(archived / "raw.json")):
            raise ValueError(f"{key} 的成功收据与原件不符")
        inputs[key] = actual
        return json.loads(report.read_bytes())

    sdk_exit = verified("sdk-exit-" + batch)
    sdk = verified("sdk-" + batch)
    mapping = verified("current-migration-" + batch)
    migration = verified("migration-" + batch)
    engineering = verified("engineering-" + batch)
    recovery = verified("recovery-" + batch)
    fixed = sdk["source_digests"]
    archive_hash = digest(ROOT / sdk["archive"])
    if not (sdk_exit["archive_sha256"] == sdk["archive_sha256"] == mapping["archive_sha256"] == archive_hash
            and all(r["source_digests"] == fixed for r in (sdk_exit, migration, recovery))
            and all(engineering["sources"].get(k) == v for k, v in fixed.items())
            and engineering["unchanged_during_verification"] and engineering["passed"]
            and migration["source_unchanged"] and migration["execution_complete"] and migration["all_java_assertions_passed"]
            and recovery["source_unchanged"] and all(r["passed"] for r in recovery["cases"])):
        raise ValueError("SDK、工程、迁移和恢复证据不属于同一成功候选")
    for key, observed in inputs.items():
        if key in sdk_exit["evidence"] and sdk_exit["evidence"][key] != observed:
            raise ValueError(f"SDK 引用的 {key} 摘要不同")

    profiles = {}
    static = set()
    for check in engineering["checks"]:
        cmd = check["command"]
        if check["exit_code"]:
            raise ValueError(f"未通过门禁 {cmd}")
        if "tools/check_rust_contracts.py" in cmd:
            static.update(re.findall(r"^([a-z0-9_]+): 通过$", check["stdout"], re.M))
        if "--no-fail-fast" not in cmd:
            continue
        version = "1.85" if "RUSTUP_TOOLCHAIN=1.85.0" in cmd else "1.93"
        cfg = "nostd" if "--no-default-features" in cmd else "std"
        name = version + "-" + cfg
        if name in profiles:
            raise ValueError(f"重复的完整回归配置 {name}")
        profiles[name] = set(re.findall(r"^test (.*?) \.\.\. ok$", check["stdout"], re.M))
    if set(profiles) != {"1.85-std","1.93-std","1.85-nostd","1.93-nostd"} or not static:
        raise ValueError("缺少完整工程配置或静态合同输出")

    def selected(item):
        return item["id"].split("#", 1)[0] in CLASSES

    latest = [a for a in mapping["assertions"] if selected(a)]
    original = {a["id"]: a for a in migration["cases"] if selected(a)}
    if len(latest) != len(original) or {r["id"] for r in latest} != original.keys():
        raise ValueError("当前 JVM 与已执行迁移清单的断言集合不一致")
    cases = []
    observed = {}
    for row in latest:
        entry = original[row["id"]]
        names = row["rust_tests"]
        if not names or entry["status"] != "通过" or set(names) != set(entry.get("rust_tests", [entry["rust_test"]])):
            raise ValueError(f"{row['id']} 的映射或执行结果不同")
        for name in names:
            if name.startswith("contract::"):
                if name.removeprefix("contract::") not in static:
                    raise ValueError(f"静态合同未执行 {name}")
                observed[name] = ["工程静态合同"]
            else:
                actual = name.removeprefix("unit::")
                found = sorted(cfg for cfg, tests in profiles.items() if actual in tests)
                if not {"1.85-std", "1.93-std"}.issubset(found) or (("1.85-nostd" in found) != ("1.93-nostd" in found)):
                    raise ValueError(f"{name} 的工具链执行证据不完整 {found}")
                observed[name] = found
        cases.append({k: row[k] for k in ("id","file","line","operation","rust_tests")})
    counts = Counter(a["id"].split("#",1)[0] for a in cases)
    if counts.keys() != CLASSES:
        raise ValueError("至少一个 JVM 类缺少执行观察")
    return dict(success=True, execution=context(), scope="JVM 资源与深控制流六个测试类的逐断言执行审查",
                tests=len(cases), methods=len({a["id"].split("/")[0] for a in cases}), classes=counts,
                observations=observed, cases=cases, inputs=inputs, source_digests=fixed,
                jvm_commit=mapping["commit"], archive_sha256=archive_hash, recovery=recovery["cases"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", required=True)
    args = parser.parse_args()
    if Path.cwd() != ROOT or not re.fullmatch(r"[a-z0-9][a-z0-9-]+", args.batch):
        parser.error("需要指定远端目录和有效批次")
    result = audit(args.batch)
    path = ROOT / "docs/evidence" / ("resource-migration-" + args.batch + ".json")
    with path.open("x") as out:
        json.dump(result, out, ensure_ascii=False, indent=2)
    print(json.dumps({k: result[k] for k in ("tests","methods","classes")}, ensure_ascii=False))
