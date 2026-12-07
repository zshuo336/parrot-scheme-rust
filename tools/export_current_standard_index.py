"""把当前 JVM 快照的 R6RS 声明与本次已通过的 Rust 测试关联起来。"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import tempfile

from current_jvm import extract_current

ROOT = Path(__file__).resolve().parents[1]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def checked_report(path):
    raw = path.read_bytes()
    receipt = json.loads(path.with_name("report.json").read_bytes())
    if not receipt["passed"] or receipt["source_sha256"] != sha(raw):
        raise ValueError(f"未通过或摘要不匹配的原始报告 {path.name}")
    return json.loads(raw), sha(raw)


def generate(source, snapshot, standard, migration):
    verified = standard["verification"]
    if (not standard["success"] or not standard["source_unchanged"] or not verified["passed"]
            or not migration["execution_complete"] or not migration["all_java_assertions_passed"]
            or not migration["source_unchanged"] or migration["source_digests"] != standard["source_digests"]
            or standard["archive_sha256"] != migration["archive_sha256"]
            or snapshot["archive_sha256"] != standard["archive_sha256"]):
        raise ValueError("两个验收报告须来自同一通过的源码与当前 JVM 快照")
    by_method = defaultdict(dict)
    for row in migration["cases"]:
        method, ordinal = row["id"].rsplit("/", 1)
        if row["status"] != "通过" or not row["rust_tests"] or ordinal in by_method[method]:
            raise ValueError(f"缺少唯一的通过记录 {row['id']}")
        by_method[method][ordinal] = row["rust_tests"]

    base = source / "testkit/standard"
    raw = (base / "index.json").read_bytes()
    if sha(raw) != verified["index_sha256"]:
        raise ValueError("规范声明与审核时的索引不同")
    declarations = {row["id"]: dict(signature=row["signature"], page=row["page"], evidence=[])
                    for row in json.loads(raw)["declarations"]}
    obligations = {}
    method_entries = defaultdict(set)

    for path in sorted(base.glob("*-obligations.json")):
        bundle = json.loads(path.read_bytes())
        if bundle["traceability_sha256"] != sha(raw):
            raise ValueError(f"声明关联的来源不同 {path.name}")
        def methods(keys):
            result = []
            for key in keys:
                test = bundle["tests"][key]
                method = test["class"].rsplit(".", 1)[-1] + "#" + test["method"]
                if method not in by_method:
                    raise ValueError(f"缺少 Rust 断言 {method}")
                result.append(method)
            if not result:
                raise ValueError(f"规范项目缺少测试 {path.name}")
            return result

        for row in bundle.get("declarations", []):
            entry = declarations[row["id"]]
            if row["signature"] != entry["signature"]:
                raise ValueError(f"声明签名不同 {row['id']}")
            evidence = {side: methods(row[side]) for side in ("positive", "negative")}
            entry["evidence"].append(dict(bundle=path.name, **evidence))
            for names in evidence.values():
                for name in names:
                    method_entries[name].add(row["id"])
        for row in bundle["obligations"]:
            identity = row["id"]
            names = methods(row["tests"])
            if identity in obligations or names != standard["obligation_methods"][identity]:
                raise ValueError(f"规范义务与验收记录不同 {identity}")
            obligations[identity] = {key: row[key] for key in
                                     ("section", "requirement", "strength", "status", "positive", "negative")}
            obligations[identity].update(bundle=path.name, methods=names)
            for name in names:
                method_entries[name].add(identity)
    if (len(declarations) != verified["declarations"] or not all(row["evidence"] for row in declarations.values())
            or set(obligations) != set(standard["obligation_methods"])):
        raise ValueError("声明或义务存在未关联条目")

    reverse = defaultdict(set)
    for method, entries in method_entries.items():
        for names in by_method[method].values():
            for name in names:
                reverse[name].update(entries)
    return dict(standard="R6RS", complete_conformance=verified["complete_conformance"],
                jvm_commit=snapshot["base_commit"], jvm_archive_sha256=snapshot["archive_sha256"],
                declarations=declarations, obligations=obligations,
                method_assertions={name: by_method[name] for name in sorted(method_entries)},
                rust_test_entries={name: sorted(entries) for name, entries in sorted(reverse.items())})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--standard", required=True, type=Path, help="本批标准审查的 raw.json")
    parser.add_argument("--migration", required=True, type=Path, help="同源码的迁移 raw.json")
    parser.add_argument("--output", required=True, type=Path, help="新的 JSON 文件")
    args = parser.parse_args()
    standard, standard_digest = checked_report(args.standard)
    migration, migration_digest = checked_report(args.migration)
    if standard["migration_sha256"] != migration_digest:
        raise ValueError("标准审查所用的迁移原件与指定报告不同")
    with tempfile.TemporaryDirectory(dir=ROOT / ".runtime") as directory:
        source, snapshot = extract_current(Path(directory))
        index = generate(source, snapshot, standard, migration)
    index.update(standard_report_sha256=standard_digest, migration_report_sha256=migration_digest)
    encoded = json.dumps(index, ensure_ascii=False, indent=2) + "\n"
    with args.output.open("x", encoding="utf-8") as stream:
        stream.write(encoded)
    print(len(index["declarations"]), len(index["obligations"]), len(index["rust_test_entries"]))


if __name__ == "__main__":
    main()

