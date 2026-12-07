"""核对修正 JVM 相对原版新增的方法与同一离线 SDK 的实际测试输出。"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

from audit_current_jvm_migration import ROOT, read, require, sha, unique
from evidence_context import context
from jvm_cli_artifacts import reviewed_artifacts
from run_update_regression import source_digests


def junit_methods(report_path, report):
    catalog = ROOT / ".env/jvm-review" / report_path.stem / "source-test-catalog.json"
    require(report["success"] and report["source_unchanged"]
            and sha(catalog) == report["catalog_sha256"], "JUnit 来源或目录无效")
    methods = unique(read(catalog)["methods"], "id")
    require(sorted(methods) == report["declared_methods"] == report["executed_methods"],
            "JUnit 声明与实际执行不一致")
    return methods, catalog


def method_targets(reference, additions):
    registered = {}
    manifests = []
    patches = {entry["patch_sha256"] for entry in reference["java_reference_patch"].values()
               if isinstance(entry, dict) and "patch_sha256" in entry}
    for path in sorted((ROOT / "compat").glob("jvm-*.json")):
        doc = read(path)
        if doc.get("patch_sha256") not in patches:
            continue
        methods = doc.get("rust_methods") or doc.get("methods")
        if not isinstance(methods, dict):
            continue
        for name, test in methods.items():
            method = name.replace(".", "#", 1)
            require(method in additions and method not in registered, "新增方法清单重复或失配：" + method)
            registered[method] = {test}
        manifests.append(path)

    # 执行器合同含独立宿主测试；这里只选本次 core/cli 目录的 AST 登记点。
    path = ROOT / "compat/jvm-executor-pause-20261201.json"
    manifests.append(path)
    contract = read(path)
    points = unique(contract["points"], "id")
    for name in additions.keys() - registered.keys():
        entries = additions[name]["assertions"]
        require(entries and all(a["id"] in points for a in entries), "缺少新增方法映射：" + name)
        require({p for p in points if p.rsplit("/", 1)[0] == name} == {a["id"] for a in entries},
                "执行器登记点数量变化：" + name)
        tests = set()
        for entry in entries:
            point = points[entry["id"]]
            require((point["java_expression"], point["operation"]) == (entry["source"], entry["operation"]),
                    "执行器断言已变化：" + entry["id"])
            tests.add("java_executor::" + point["rust_test"])
        registered[name] = tests
    return registered, manifests


def sdk_test(target, passed):
    # 清单可引用 Rust 源文件中的局部函数；缺省模块时需唯一匹配。
    if ".rs::" in target:
        path, short = target.split(".rs::", 1)
        require((ROOT / (path + ".rs")).is_file(), "Rust 路径不存在：" + path)
    elif "::" not in target:
        short = target
    else:
        short = None
    if short is not None:
        matches = [name for name in passed if name == short or name.endswith("::" + short)]
        require(len(matches) == 1, "Rust 局部测试名不唯一：" + target)
        target = matches[0]
    require(passed[target] == 1, "SDK 中缺少唯一通过记录：" + target)
    return target


def suite_passes(sdk, profile):
    no_std = profile == "full-nostd"
    suites = [s for s in sdk["steps"] if "test" in s["command"]
              and ("--no-default-features" if no_std else "--workspace") in s["command"]
              and ("--no-default-features" in s["command"]) == no_std]
    require(len(suites) == 1 and suites[0]["exit_code"] == 0, "缺少成功的 SDK 测试：" + profile)
    passed = Counter(re.findall(r"^test (.+) \.\.\. ok$", suites[0]["stdout"], re.M))
    require(sum(passed.values()) == sdk["test_counts"][profile], "SDK 通过记录数不匹配：" + profile)
    return passed


def working_snapshot(args, reference, current, targets, sdk, std):
    require(args.snapshot and args.working_junit, "此候选需要原版工作区的冻结清单和 JUnit 报告")
    snapshot, working = read(args.snapshot), read(args.working_junit)
    archive = args.snapshot.with_name("input.tar")
    require(snapshot["kind"] == "working-tree" and sha(archive) == snapshot["archive_sha256"]
            and working["working_snapshot"] == dict(base_commit=snapshot["base_commit"],
                archive_sha256=sha(archive), manifest_sha256=sha(args.snapshot))
            and working["source_before"] == snapshot["files"], "原版 JUnit 与冻结工作区不同")
    methods, catalog = junit_methods(args.working_junit, working)
    require(methods == current, "原版与修正参考的方法体或 AST 断言登记点不同")
    totals = dict(tests=len(methods), failures=0, errors=0, skipped=0)
    require(working["totals"] == reference["totals"] == totals, "原版或修正参考的 JUnit 执行不完整")
    chain = [
        ("inverse_circular_delta", "jvm-inverse-circular-20261203.json", 2),
        ("ordered_traversal_delta", "jvm-ordered-traversal-20261203.json", 2),
        ("binary32_rounding_delta", "jvm-binary32-rounding-20261203.json", 2),
        ("collection_range_delta", "jvm-collection-range-20261203.json", 2),
    ]
    if "string_append_scalar_delta" in reference["java_reference_patch"]:
        chain.append(("string_append_scalar_delta", "jvm-string-append-scalar-20261203.json", 1))
    nostd = suite_passes(sdk, "full-nostd")
    matched = {}
    inputs = [args.snapshot, args.working_junit, catalog]
    for key, filename, count in chain:
        manifest = ROOT / "compat" / filename
        change = read(manifest)
        patch = ROOT / change["patch"]
        require(change == reference["java_reference_patch"][key] and sha(patch) == change["patch_sha256"],
                "工作区补丁与参考报告不同：" + key)
        require(len(change["rust_methods"]) == change["additional_junit_methods"] == count,
                "工作区增量方法数不符：" + key)
        for name, test in change["rust_methods"].items():
            require(name not in matched and targets.get(name) == {test}, "增量方法迁移映射不同：" + name)
            matched[name] = {"std": sdk_test(test, std), "no_std": sdk_test(test, nostd),
                             "assertion_ids": [a["id"] for a in methods[name]["assertions"]]}
            require(matched[name]["assertion_ids"], "增量方法没有断言：" + name)
        inputs.extend([manifest, patch])
    return dict(methods=len(methods), changed=matched, snapshot_sha256=sha(archive)), inputs


def audit(args):
    original, reference, prior, sdk = map(read, (args.original, args.reference, args.audit, args.sdk))
    old, original_catalog = junit_methods(args.original, original)
    current, reference_catalog = junit_methods(args.reference, reference)
    require(sdk["shared_examples"]["java_reference_sha256"] == sha(args.reference),
            "SDK 共享示例使用了不同的 JVM 参考")
    if "string_append_scalar_delta" in reference["java_reference_patch"] or "cli_artifacts" in reference:
        jar = ROOT / ".env/jvm-review" / args.reference.stem / "scheme-cli.jar"
        expected = reviewed_artifacts(ROOT, jar, reference)
        examples = sdk["shared_examples"]
        require(examples.get("cli_artifacts") == expected
                and examples["jar_sha256"] == expected[str(jar.relative_to(ROOT))],
                "SDK 运行的 JAR 或依赖与 JUnit 不同")
    archive = ROOT / sdk["archive"]
    require(prior["success"] and sdk["success"] and sdk["source_unchanged"]
            and prior["archive_sha256"] == sdk["archive_sha256"] == sha(archive)
            and sdk["source_digests"] == source_digests(), "原版迁移裁定、SDK 与当前源码不一致")
    for path in (args.sdk, args.original):
        require(prior["sources"].get(str(path.relative_to(ROOT))) == sha(path), "原版迁移裁定输入不匹配")
    require(old.keys() <= current.keys(), "修正参考移除了既有方法")
    for name, method in old.items():
        require(method["source"] == current[name]["source"], "既有方法体已变化：" + name)
    additions = {k: current[k] for k in sorted(current.keys() - old.keys())}
    targets, manifests = method_targets(reference, additions)
    passed = suite_passes(sdk, "full-std")
    rows = [{"method": name, "source": current[name]["file"],
             "assertion_ids": [a["id"] for a in current[name]["assertions"]],
             "rust_tests": sorted({sdk_test(t, passed) for t in targets[name]})}
            for name in additions]
    paths = [args.original, args.reference, args.audit, args.sdk, original_catalog, reference_catalog,
             Path(__file__), *manifests]
    extra = {}
    if "collection_range_delta" in reference["java_reference_patch"]:
        extra["working_snapshot"], inputs = working_snapshot(args, reference, current, targets, sdk, passed)
        paths.extend(inputs)
    else:
        require(not args.snapshot and not args.working_junit, "此参考缺少对应的集合索引增量补丁")
    require(source_digests() == sdk["source_digests"], "核对期间源码发生变化")
    return dict(success=True, tests=len(rows), base_methods=len(old), total_methods=len(current),
                original_points=prior["tests"], added_points=sum(len(r["assertion_ids"]) for r in rows),
                archive_sha256=sdk["archive_sha256"], source_digests=sdk["source_digests"],
                source_unchanged=True, methods=rows, **extra,
                sources={str(p.relative_to(ROOT)):sha(p) for p in paths},
                scope="原版沿用同一 SDK 的逐断言裁定。新增方法关联实际通过的 Rust 用例，逐项列出 JVM AST 登记点。")


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit("只允许在指定远端执行")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("original", "reference", "audit", "sdk", "report"):
        parser.add_argument("--" + name, required=True, type=lambda value: Path(value).resolve())
    parser.add_argument("--working-junit", type=lambda value: Path(value).resolve())
    parser.add_argument("--snapshot", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    for name, path in vars(args).items():
        if path is not None:
            path.relative_to(ROOT / (".runtime" if name == "snapshot" else "docs/evidence"))
    result = dict(success=False, execution=context())
    with args.report.open("x") as stream:
        try:
            result.update(audit(args))
        except (ValueError, KeyError, OSError) as error:
            result["error"] = str(error)
        json.dump(result, stream, indent=2, ensure_ascii=False)
    print({k:v for k,v in result.items() if k in ("success","tests","total_methods","added_points","error")})
    return 0 if result["success"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
