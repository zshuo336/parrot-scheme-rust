"""从两份原版目录、独立参考和包外执行记录核验 12 月 4 日的变更。"""
import argparse
import json
from pathlib import Path

from audit_current_jvm_migration import ROOT, read, require, sha
from audit_reference_sdk_migration import junit_methods, sdk_test, suite_passes
from evidence_context import context
from jvm_cli_artifacts import reviewed_artifacts
from run_update_regression import source_digests


def checked_snapshot(path, review, manifest_hash):
    manifest = read(path)
    archive = path.with_name("input.tar")
    require(sha(path) == manifest_hash and sha(archive) == manifest["archive_sha256"]
            and review["working_snapshot"] == {
                "manifest_sha256": manifest_hash, "archive_sha256": manifest["archive_sha256"],
                "base_commit": manifest["base_commit"]}
            and manifest["files"] == review["source_before"] == review["source_after"],
            "原版报告与对应工作区快照不一致")
    return manifest


def method_changes(old, new, manifest):
    added = set(new) - set(old)
    removed = set(old) - set(new)
    changed = {name for name in old.keys() & new.keys()
               if (old[name]["file"], old[name]["source"]) != (new[name]["file"], new[name]["source"])}
    require(added == set(manifest["rust_methods"]), "新增方法与迁移清单不同")
    require(removed == set(manifest["removed_methods"]), "移除方法与迁移清单不同")
    require(changed == set(manifest["changed_methods"]), "修改方法与迁移清单不同")
    require(len(added) - len(removed) == manifest["additional_junit_methods"], "方法净增长不符")
    return {**manifest["rust_methods"], **manifest["changed_methods"]}


def audit(args):
    if getattr(args, "equal_periods", False):
        manifest_name, reference_key = "jvm-equal-periods-20261204.json", "equal_periods_delta"
    elif args.cons_star:
        manifest_name, reference_key = "jvm-cons-star-20261204.json", "cons_star_delta"
    elif args.port_range:
        manifest_name, reference_key = "jvm-port-range-20261204.json", "port_range_delta"
    else:
        manifest_name, reference_key = "jvm-language-update-20261204.json", "language_update_delta"
    manifest_path = ROOT / "compat" / manifest_name
    manifest = read(manifest_path)
    patch = ROOT / manifest["patch"]
    require(sha(patch) == manifest["patch_sha256"], "修正参考补丁摘要变化")
    old, original, reference, sdk = map(read, (args.previous_junit, args.original, args.reference, args.sdk))
    checked_snapshot(args.previous_snapshot, old, manifest["previous_manifest_sha256"])
    latest = checked_snapshot(args.snapshot, original, manifest["upstream_manifest_sha256"])
    require(latest["archive_sha256"] == manifest["upstream_archive_sha256"], "原版输入归档不同")
    catalogs = []
    methods = []
    for path, review in [(args.previous_junit, old), (args.original, original), (args.reference, reference)]:
        entries, catalog = junit_methods(path, review)
        require(review["totals"] == dict(tests=len(entries), failures=0, errors=0, skipped=0),
                "JUnit 未逐名全部通过")
        methods.append(entries)
        catalogs.append(catalog)
    prior, current, corrected = methods
    require(current == corrected, "原版与修正参考的 Javac 方法、断言或来源不一致")
    require(reference["java_reference_patch"][reference_key] == manifest
            and reference["source_before"] == reference["source_after"]
            and all(reference["source_before"].get(path) == after
                    for path, (_, after) in manifest["files"].items()), "修正参考不是本次补丁")
    targets = method_changes(prior, current, manifest)

    sources = source_digests()
    archive = ROOT / sdk["archive"]
    require(sdk["success"] and sdk["source_unchanged"] and sdk["source_digests"] == sources
            and sha(archive) == sdk["archive_sha256"], "SDK 与当前语言源码不一致")
    examples = sdk["shared_examples"]
    jar = ROOT / ".env/jvm-review" / args.reference.stem / "scheme-cli.jar"
    artifacts = reviewed_artifacts(ROOT, jar, reference)
    require(examples["java_reference_sha256"] == sha(args.reference)
            and examples["cli_artifacts"] == artifacts
            and examples["jar_sha256"] == sha(jar), "SDK 示例使用的 JVM 不同")
    profiles = {name: suite_passes(sdk, "full-" + name) for name in ("std", "nostd")}
    rows = {}
    for method, target in sorted(targets.items()):
        points = current[method]["assertions"]
        require(points and len({p["id"] for p in points}) == len(points), "断言缺失或重复：" + method)
        rows[method] = dict(assertions=[dict(id=p["id"], operation=p["operation"], source=p["source"]) for p in points],
                            **{name: sdk_test(target, passed) for name, passed in profiles.items()})
    if getattr(args, "equal_periods", False):
        engine_test = sdk_test("equal_compares_different_periods_and_observes_mutations_across_calls", profiles["std"])
    elif args.cons_star:
        engine_test = sdk_test("cons_star_handles_long_apply_without_changing_the_argument_list", profiles["std"])
    else:
        engine_case = ("intrinsic_probe_keeps_macro_handler_port_state_wind_and_session_reuse" if args.port_range
                       else "unaffordable_hashtable_clear_preserves_entries_in_the_interaction")
        engine_test = sdk_test("java_public_probes::" + engine_case, profiles["std"])
    inputs = [manifest_path, patch, args.previous_snapshot, args.snapshot, args.previous_junit,
              args.original, args.reference, args.sdk, *catalogs]
    require(source_digests() == sources, "核对期间 Rust 源码变化")
    return dict(success=True, scope="只裁定本次新增、修改及移除的方法；保留全范围迁移验收。",
                methods=rows, removed=manifest["removed_methods"], std_engine_test=engine_test,
                archive_sha256=sdk["archive_sha256"], junit_methods=len(current),
                sources={str(p.relative_to(ROOT)): sha(p) for p in inputs})


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit("只允许在指定远端执行")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous-snapshot", "snapshot", "previous-junit", "original", "reference", "sdk", "report"):
        parser.add_argument("--" + name, required=True, type=lambda x: Path(x).resolve())
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--port-range", action="store_true", help="核对端口读取更新")
    group.add_argument("--equal-periods", action="store_true", help="核对不同周期循环结构的等价比较")
    group.add_argument("--cons-star", action="store_true", help="核对长列表 cons* 更新")
    args = parser.parse_args()
    for name, path in vars(args).items():
        if not isinstance(path, Path):
            continue
        path.relative_to(ROOT / (".runtime" if "snapshot" in name else "docs/evidence"))
    result = dict(success=False, execution=context())
    with args.report.open("x") as output:
        try:
            result.update(audit(args))
        except (KeyError, ValueError, OSError) as error:
            result["error"] = str(error)
        json.dump(result, output, ensure_ascii=False, indent=2)
    return 0 if result["success"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
