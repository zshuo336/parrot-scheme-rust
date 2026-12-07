"""将冻结上游的公开 R6RS 程序分别交给两端 CLI，核对输出及退出码。"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

from current_jvm import current_manifest
from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    if Path.cwd() != ROOT or ROOT != (Path.home() / 'parrot/lang/scheme'):
        parser.error("请从指定远端隔离环境运行")
    manifest = args.snapshot.resolve(strict=True)
    manifest.relative_to(ROOT / ".runtime")
    report = args.report.resolve()
    if report.exists() or report.parent != ROOT / "docs/evidence":
        parser.error("需使用新的项目证据路径")
    reference_config = current_manifest()
    reference, junit, jar, artifacts = current_cli(ROOT)
    raw = manifest.read_bytes()
    snap = json.loads(raw)
    if snap["upstream"] != reference["upstream"] or snap["status"]:
        raise ValueError("新快照来源或工作区状态不符")
    # 允许语料或验证文档增量，共用已经验收的 JVM 构建输入。
    allowed = {"docs/VERIFICATION.md"}
    for key in snap["files"].keys() | reference["files"].keys():
        if key.startswith("testkit/r6rs/") or key in allowed:
            continue
        if any(snap[field].get(key) != reference[field].get(key) for field in ("files", "modes")):
            raise ValueError("JVM 构建输入变化，必须重新构建 CLI：" + key)
    archive = manifest.with_name("input.tar")
    if sha(archive.read_bytes()) != snap["archive_sha256"]:
        raise ValueError("归档摘要不同")
    cases = {}
    owners = {}
    assets = {}
    with tarfile.open(archive, "r:") as tar:
        for name in sorted(snap["files"]):
            if not (name.startswith("testkit/r6rs/") and name.endswith(".json")):
                continue
            contents = tar.extractfile(name).read()
            assets[name] = sha(contents)
            if assets[name] != snap["files"][name]:
                raise ValueError(name)
            for case in json.loads(contents)["cases"]:
                key = case["id"]
                item = case["program"], case["stdout"]
                if key in cases and cases[key] != item:
                    raise ValueError("重复用例的输入或预期不同：" + key)
                cases[key] = item
                owners.setdefault(key, []).append(name)
    sources = source_digests()
    subprocess.run(["cargo","build","--offline","--locked","--release","-p","parrot-scheme-rust-cli","--bin","parrot-scheme-rust"], check=True)
    rust = ROOT / ".env/target/release/parrot-scheme-rust"
    java = ROOT / ".env/jdk/bin/java"
    executables = {str(path): sha(path.read_bytes()) for path in (rust, java, jar)}
    def run_case(item):
        key, (source, expected) = item
        result = dict(id=key, owners=owners[key], source_sha256=sha(source.encode()), expected=expected)
        for platform, command in (("rust",[rust]), ("jvm",[java,"-Xmx128m","-jar",jar])):
            with tempfile.TemporaryDirectory(dir=ROOT / ".env/tmp") as work:
                filename = Path(work) / "program.ss"
                filename.write_bytes(source.encode())
                try:
                    run = subprocess.run([*command, filename], cwd=work, capture_output=True, timeout=45)
                    result[platform] = dict(exit_code=run.returncode, stdout=run.stdout.decode(), stderr=run.stderr.decode())
                except (subprocess.TimeoutExpired, UnicodeDecodeError) as err:
                    result[platform] = dict(error=type(err).__name__)
        result["passed"] = result["jvm"] == result["rust"] == dict(exit_code=0, stdout=expected, stderr="")
        return result
    rows = []
    with ThreadPoolExecutor(max_workers=4) as pool:
        for row in pool.map(run_case, cases.items()):
            rows.append(row)
            if not row["passed"] or len(rows) % 100 == 0:
                print(len(rows), row["id"], row["passed"], flush=True)
    unchanged = (sources == source_digests() and current_manifest() == reference_config and sha(manifest.read_bytes()) == sha(raw)
                 and all(sha(Path(path).read_bytes()) == h for path,h in executables.items())
                 and all(sha((ROOT / path).read_bytes()) == h for path,h in artifacts.items()))
    passed = sum(row["passed"] for row in rows)
    result = dict(success=unchanged and passed == len(cases) and passed > 0, tests=len(cases), passed=passed,
                  entries=sum(map(len, owners.values())), cases=rows, assets=assets, revision=snap["base_commit"],
                  archive_sha256=snap["archive_sha256"], manifest_sha256=sha(raw), junit_sha256=sha(junit.read_bytes()),
                  jvm_revision=reference["base_commit"], jvm_archive=reference["archive_sha256"], artifacts=artifacts,
                  executables=executables, execution=context(), source_digests=sources, source_unchanged=unchanged)
    with report.open("x") as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2)
    print(result["passed"], result["tests"], result["entries"], flush=True)
    return 0 if result["success"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
