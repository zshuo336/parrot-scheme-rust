"""在最终 SDK 上重放完整方法与断言映射，包括变更前后保留的断言。"""
import argparse
import json
from pathlib import Path

from audit_current_jvm_migration import ROOT, read, require, sha, unique
from audit_reference_sdk_migration import junit_methods, sdk_test, suite_passes
from evidence_context import context
from run_update_regression import source_digests


def historical_mapping(base):
    acceptance = read(base("acceptance"))
    require(acceptance["success"] and sha(ROOT / acceptance["archive"]) == acceptance["archive_sha256"],
            "历史验收与归档不一致")
    for kind in ("original-audit", "reference-audit", "reference"):
        require(sha(base(kind)) == acceptance["receipts"][kind], "历史登记摘要不符：" + kind)
    old, catalog = junit_methods(base("reference"), read(base("reference")))
    direct, extra = read(base("original-audit")), read(base("reference-audit"))
    require(direct["success"] and extra["success"] and direct["archive_sha256"] ==
            extra["archive_sha256"] == acceptance["archive_sha256"], "历史映射来源不一致")
    targets = {key: row["rust_tests"] for key, row in unique(direct["assertions"], "id").items()}
    for method in extra["methods"]:
        for point in method["assertion_ids"]:
            require(point not in targets, "历史断言映射重复：" + point)
            targets[point] = method["rust_tests"]
    require(targets.keys() == {a["id"] for m in old.values() for a in m["assertions"]}
            and len(targets) == acceptance["assertion_points"], "历史断言集合不完整")
    return old, targets, catalog


def audit(args):
    e = ROOT / "docs/evidence"
    base = lambda kind: e / ("wide-exact-sdk-20261203-r01-" + kind + ".json")
    old, inherited, old_catalog = historical_mapping(base)
    sdk, delta = read(args.sdk), read(args.delta)
    current, catalog = junit_methods(args.reference, read(args.reference))
    sources = source_digests()
    require(sdk["success"] and sdk["source_unchanged"] and sdk["source_digests"] == sources
            and delta["success"] and delta["archive_sha256"] == sdk["archive_sha256"] == sha(ROOT / sdk["archive"]),
            "增量裁定与当前源码或 SDK 不匹配")
    for p in (args.reference, args.sdk, catalog):
        require(delta["sources"][str(p.relative_to(ROOT))] == sha(p), "增量裁定来源不匹配")
    require(len(current) == delta["junit_methods"], "JVM 方法计数不同")
    std = suite_passes(sdk, "full-std")
    contracts, probes = read(args.contracts), read(args.probes)
    require(contracts["passed"] and probes["passed"] and probes["unchanged_during_verification"],
            "宿主合同或探针未完整执行")
    for path, digest in probes["sources"].items():
        require(sha(ROOT/path) == digest, "探针来源变化：" + path)
    extra = {}
    for row in contracts["cases"]:
        require(row["passed"] and sha(ROOT / "compat/contracts" / (row["id"]+".rs")) == row["source_sha256"],
                "编译合同结果与源码不符")
        extra["contract::"+row["id"]] = args.contracts
    for row in probes["cases"]:
        require(row["passed"] and len(row["runs"]) == row["processes"] > 0
                and all(r["passed"] and r["exit_code"] == 0 for r in row["runs"]), "宿主探针执行不完整")
        extra["probe::"+row["id"]] = args.probes
    corrected = read(args.reference)["java_reference_patch"]
    recent = {}
    paths = [base("acceptance"), base("reference"), base("reference-audit"), base("original-audit"),
             old_catalog, catalog, args.sdk, args.delta, args.reference, args.contracts, args.probes, Path(__file__)]
    chain = [("collection_range_delta","jvm-collection-range-20261203.json"),
             ("string_append_scalar_delta","jvm-string-append-scalar-20261203.json"),
             ("language_update_delta","jvm-language-update-20261204.json")]
    if "port_range_delta" in corrected:
        chain.append(("port_range_delta", "jvm-port-range-20261204.json"))
    if "cons_star_delta" in corrected:
        chain.append(("cons_star_delta", "jvm-cons-star-20261204.json"))
    if "equal_periods_delta" in corrected:
        chain.append(("equal_periods_delta", "jvm-equal-periods-20261204.json"))
    removed = set()
    modified = {}
    for key, filename in chain:
        path = ROOT / "compat" / filename
        change = read(path)
        require(corrected[key] == change and sha(ROOT/change["patch"]) == change["patch_sha256"],
                "JVM 补丁与迁移清单不符")
        for name in change.get("removed_methods", []):
            if name in old:
                removed.add(name)
            else:
                require(name in recent, "移除的方法没有历史来源：" + name)
            recent.pop(name, None)
            modified.pop(name, None)
        recent.update(change["rust_methods"])
        modified.update(change.get("changed_methods", {}))
        paths.extend([path, ROOT/change["patch"]])
    require(current.keys()-old.keys() == recent.keys() and old.keys()-current.keys() == removed
            and set(delta["removed"]) == set(change["removed_methods"]), "历史至当前的方法增删不符")
    changed = {k for k in current.keys() & old.keys() if current[k]["source"] != old[k]["source"]}
    require(changed == modified.keys(), "出现未登记的既有方法变更")
    recent.update(modified)
    rows = []
    for name, method in sorted(current.items()):
        previous = old.get(name, {})
        previous_points = unique(previous.get("assertions", []), "id")
        if previous:
            require(previous["file"] == method["file"], "方法文件发生变化：" + name)
        if name not in recent:
            require([a["id"] for a in method["assertions"]] == list(previous_points), "既有断言顺序变化：" + name)
        for point in method["assertions"]:
            point_id = point["id"]
            before = previous_points.get(point_id)
            if before and (before["source"], before["operation"]) == (point["source"], point["operation"]):
                names = inherited[point_id]
            else:
                require(name in recent, "缺少现行断言映射：" + point_id)
                names = [recent[name]]
            verified = []
            for target in names:
                if target.startswith(("contract::","probe::")):
                    require(target in extra, "缺少本次执行：" + target)
                    verified.append(target)
                else:
                    verified.append(sdk_test(target.removeprefix("unit::").removeprefix("cli::"), std))
            require(verified, "断言没有 Rust 执行记录：" + point_id)
            rows.append(dict(id=point_id,file=method["file"],line=point["line"],operation=point["operation"],
                             source=point["source"],rust_tests=verified))
    unique(rows, "id")
    require(source_digests() == sources, "核对期间源码发生变化")
    return dict(success=True, tests=len(rows), methods=len(current), assertions=rows, removed=delta["removed"],
                archive_sha256=sdk["archive_sha256"], source_digests=sources, source_unchanged=True,
                sources={str(p.relative_to(ROOT)):sha(p) for p in paths},
                scope="冻结 JVM 的 core/cli 全部方法和 AST 断言，对应最终包外用例及同源编译合同、宿主探针。")


if __name__ == "__main__":
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit("只允许在指定远端执行")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("sdk","reference","delta","contracts","probes","report"):
        parser.add_argument("--"+name,required=True,type=lambda p:Path(p).resolve())
    args = parser.parse_args()
    for path in vars(args).values():
        path.relative_to(ROOT/"docs/evidence")
    with args.report.open("x") as out:
        result = dict(success=False,execution=context())
        try:
            result.update(audit(args))
        except (ValueError,KeyError,OSError) as err:
            result["error"] = str(err)
        json.dump(result,out,ensure_ascii=False)
    print({k:result[k] for k in ("success","tests","methods","error") if k in result})
    raise SystemExit(0 if result["success"] else 1)
