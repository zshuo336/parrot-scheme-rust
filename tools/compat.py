#!/usr/bin/env python3
"""冻结 Java 语言基线并比较输出、返回值、异常码、exit。所有写入限制在本项目。"""
import argparse
import datetime
import hashlib
import json
import os
import shutil
from pathlib import Path
import subprocess
import tempfile
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def snapshot(java_root, jar, dependencies):
    sources = sorted(set(java_root.glob("core/src/**/*")) | set(java_root.glob("cli/src/**/*"))
                     | set(java_root.glob("testkit/r6rs/*.json")) | set(java_root.glob("testkit/java/**/*.java"))
                     | set(java_root.glob("docs/reference/**/*")))
    files = {str(p.relative_to(java_root)): digest(p) for p in sources if p.is_file()}
    for relative in ["pom.xml", "core/pom.xml", "cli/pom.xml"]:
        files[relative] = digest(java_root / relative)
    catalog = java_root / "core/src/main/resources/parrot/lang/scheme/libraries.properties"
    inventory = []
    for line in catalog.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        key, values = line.split("=", 1)
        library, kind = key.rsplit(".", 1)
        for name in values.split():
            inventory.append({"library": library, "kind": kind, "name": name, "status": "待逐项差分验收"})
    return {"schema_version": 1, "java_root": str(java_root), "jar": str(jar),
            "legacy_jar_sha256": digest(jar) if jar.is_file() else None, "oracle": "isolated-source-build",
            "dependencies": {str(p): digest(p) for p in dependencies}, "source_files": files, "exports": inventory}


def build_java(java_root, baseline, java_home, runtime):
    frozen = runtime / digest(ROOT / "compat/java-baseline.json")
    source_root = frozen / "sources"
    classes = frozen / "classes"
    classes.mkdir(parents=True, exist_ok=True)
    sources = []
    for relative, expected in baseline["source_files"].items():
        original = (java_root if java_root is not None else source_root) / relative
        if digest(original) != expected:
            raise RuntimeError("编译前 Java 源码发生变化: " + relative)
        destination = source_root / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        if original.resolve() != destination.resolve():
            shutil.copyfile(original, destination)
        if digest(destination) != expected:
            raise RuntimeError("冻结源码拷贝校验失败: " + relative)
        if relative.startswith("core/src/main/java/") and relative.endswith(".java"):
            sources.append(destination)
        elif relative.startswith("core/src/main/resources/"):
            resource = classes / Path(relative).relative_to("core/src/main/resources")
            resource.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(destination, resource)
    dependency_paths = []
    for original, expected in baseline["dependencies"].items():
        original = Path(original) if java_root is not None else frozen / "dependencies" / Path(original).name
        if digest(original) != expected:
            raise RuntimeError("Java 依赖变动: " + str(original))
        dependency = frozen / "dependencies" / original.name
        dependency.parent.mkdir(parents=True, exist_ok=True)
        if original.resolve() != dependency.resolve():
            shutil.copyfile(original, dependency)
        if digest(dependency) != expected:
            raise RuntimeError("Java 依赖冻结校验失败")
        dependency_paths.append(str(dependency))
    dependency_cp = os.pathsep.join(dependency_paths)
    command([java_home / "bin/javac", "--release", "11", "-encoding", "UTF-8", "-cp", dependency_cp,
             "-d", classes, *sources, ROOT / "tools/JavaProbe.java"], timeout=120)
    build = {"oracle": "isolated-source-build", "baseline_sha256": digest(ROOT / "compat/java-baseline.json"),
             "execution": context(),
             "javac_version": subprocess.run([str(java_home / "bin/javac"), "-version"], capture_output=True, text=True, check=True).stdout.strip(),
             "classes": {str(p.relative_to(classes)): digest(p) for p in sorted(classes.rglob("*")) if p.is_file()}}
    write_json(ROOT / "docs/evidence/java-source-build.json", build)
    return str(classes) + os.pathsep + dependency_cp, build, source_root


def command(argv, timeout=20):
    result = subprocess.run([str(a) for a in argv], cwd=ROOT, text=True, capture_output=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f"命令失败 {argv[0]} ({result.returncode}): {result.stderr[-4000:]}")
    return result.stdout


def parse_probe(text):
    result = {"output": "", "values": [], "error": None, "exit_status": None}
    seen = set()
    for line in text.splitlines():
        key, value = line.split("\t", 1)
        if key == "O":
            result["output"] = bytes.fromhex(value).decode("utf-8")
        elif key == "V":
            result["values"].append(bytes.fromhex(value).decode("utf-8"))
        elif key == "E":
            result["error"] = value
        elif key == "S":
            result["exit_status"] = None if value == "none" else int(value)
        else:
            raise ValueError(f"未知探针字段: {key}")
        seen.add(key)
    if "O" not in seen or len({"E", "S"} & seen) != 1:
        raise ValueError("探针输出不完整")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--java-root", type=Path)
    parser.add_argument("--frozen", action="store_true", help="校验并使用项目内冻结源码和依赖，不访问原 Java 路径")
    parser.add_argument("--java-home", type=Path, required=True)
    parser.add_argument("--maven-repo", type=Path, default=Path.home() / ".m2/repository")
    parser.add_argument("--freeze", action="store_true", help="显式更新冻结基线")
    parser.add_argument("--full", action="store_true", help="额外运行 Java 全部 R6RS JSON 用例；任何差异导致非零退出")
    parser.add_argument("--snapshot-only", action="store_true", help="只冻结源码索引，不编译或运行；必须同时指定 --freeze")
    args = parser.parse_args()
    if args.snapshot_only and not args.freeze:
        parser.error("--snapshot-only 必须与 --freeze 同时使用")
    rust_sources = {str(p.relative_to(ROOT)): digest(p) for p in sorted((ROOT / "crates").rglob("*")) if p.is_file()}
    harness_paths = [ROOT / p for p in ["tools/compat.py", "tools/JavaProbe.java", "compat/language.json", "compat/pending.json", "Cargo.toml", "Cargo.lock"]]
    harness = {str(p.relative_to(ROOT)): digest(p) for p in harness_paths}
    manifest = ROOT / "compat/java-baseline.json"
    if args.frozen:
        if args.freeze or args.java_root:
            parser.error("--frozen 不可与 --freeze 或 --java-root 同时使用")
        baseline = json.loads(manifest.read_text())
    else:
        if args.java_root is None:
            parser.error("必须选择 --frozen 或 --java-root")
        jar = args.java_root / "cli/target/parrot-scheme-jvm-cli-0.1.0-SNAPSHOT.jar"
        dependencies = [args.maven_repo / "com/ibm/icu/icu4j/74.2/icu4j-74.2.jar",
                        args.maven_repo / "org/apache/commons/commons-numbers-complex/1.2/commons-numbers-complex-1.2.jar"]
        baseline = snapshot(args.java_root, jar, dependencies)
        if args.freeze:
            write_json(manifest, baseline)
        if not manifest.exists() or json.loads(manifest.read_text()) != baseline:
            raise SystemExit("Java 基线变动或未冻结；审查差异后使用 --freeze 显式更新。")
    if args.snapshot_only:
        print(f"已冻结 {len(baseline['source_files'])} 个文件；尚未执行兼容验收")
        return 0
    runtime = ROOT / ".runtime/compat"
    runtime.mkdir(parents=True, exist_ok=True)
    java_cp, java_build, frozen_sources = build_java(args.java_root, baseline, args.java_home, runtime)
    command(["cargo", "build", "--offline", "--workspace"])
    cases = json.loads((ROOT / "compat/language.json").read_text())["cases"]
    if args.full:
        cases.extend(json.loads((ROOT / "compat/pending.json").read_text())["cases"])
        for path in sorted((frozen_sources / "testkit/r6rs").glob("*.json")):
            for case in json.loads(path.read_text())["cases"]:
                cases.append(dict(case, id=f"java/{path.stem}/{case['id']}"))
    results = []
    with tempfile.TemporaryDirectory(dir=runtime) as temp:
        program = Path(temp) / "case.ss"
        for case in cases:
            program.write_text(case["program"], encoding="utf-8")
            record = {"id": case["id"], "program": case["program"]}
            try:
                record["java"] = parse_probe(command([args.java_home / "bin/java", "-cp", java_cp, "JavaProbe", program]))
                target_dir = Path(os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target")))
                record["rust"] = parse_probe(command([target_dir / "debug/scheme-probe", program]))
                record["passed"] = record["java"] == record["rust"]
                if "expect" in case:
                    record["passed"] &= record["java"] == case["expect"]
                if "stdout" in case:
                    record["passed"] &= record["java"]["output"] == case["stdout"]
            except (subprocess.TimeoutExpired, ValueError, RuntimeError) as error:
                record["passed"] = False
                record["harness_error"] = str(error)
            results.append(record)
            print(("通过 " if record["passed"] else "失败 ") + record["id"], flush=True)
    passed = sum(r["passed"] for r in results)
    report = {"schema_version": 1, "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "execution": context(),
              "baseline_sha256": digest(manifest), "scope": "full" if args.full else "foundation",
              "java_build": java_build,
              "harness": harness,
              "rust_sources": rust_sources,
              "unchanged_during_verification": rust_sources == {str(p.relative_to(ROOT)): digest(p) for p in sorted((ROOT / "crates").rglob("*")) if p.is_file()} and harness == {str(p.relative_to(ROOT)): digest(p) for p in harness_paths},
              "total": len(results), "passed": passed, "failed": len(results) - passed, "cases": results}
    destination = ROOT / "docs/evidence" / ("differential-full.json" if args.full else "differential-foundation.json")
    write_json(destination, report)
    print(f"{passed}/{len(results)} 通过；报告: {destination}")
    return 0 if passed == len(results) and report["unchanged_during_verification"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
