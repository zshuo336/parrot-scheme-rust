"""在独立工作目录运行当前 JVM 附带的冻结 Racket R6RS 程序，保存双端原始结果。"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from current_jvm import current_manifest, extract_current
from current_java_migration import require, sha
from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def run(output, reference, portable_io=False):
    require(ROOT == (Path.home() / 'parrot/lang/scheme'), "外部套件只允许在指定远端运行")
    output = output.resolve()
    output.relative_to(ROOT / "docs/evidence")
    require(not output.exists(), "请选择新的证据文件")
    sources = source_digests()
    upstream, reference, jar, reviewed = current_cli(ROOT, reference)
    reference_sha = sha(reference.read_bytes())
    artifacts = {ROOT / p: h for p,h in reviewed.items()}
    subprocess.run(["cargo","build","--offline","--locked","--release","-p","parrot-scheme-rust-cli","--bin","parrot-scheme-rust"],check=True)
    rust = Path(os.environ["CARGO_TARGET_DIR"]) / "release/parrot-scheme-rust"
    java = Path(os.environ["JAVA_HOME"]) / "bin/java"
    artifacts.update({rust:sha(rust.read_bytes()), java:sha(java.read_bytes())})
    require(all(sha(p.read_bytes())==h for p,h in artifacts.items()), "制品摘要变化")
    with tempfile.TemporaryDirectory(dir=ROOT/".env") as stage:
        source, snapshot = extract_current(stage)
        require(snapshot == upstream, "当前快照已改变")
        sys.path.insert(0, str(source/"tools"))
        from run_external_r6rs import classification, execute, outcome, verify_suite
        suite = source/"testkit/upstream/racket-r6rs"
        manifest = verify_suite(suite)
        inputs = suite
        hashes = {name: record["sha256"] for name, record in manifest["files"].items()}
        edits = {}
        patch_sha = None
        if portable_io:
            from run_external_r6rs import PORTABLE_PATCH, portable_source
            inputs, hashes, edits = portable_source(suite, manifest, Path(stage))
            patch_sha = sha(PORTABLE_PATCH.read_bytes())
            require(patch_sha == snapshot["files"][PORTABLE_PATCH.relative_to(source).as_posix()]
                    and patch_sha == sha((Path(stage)/PORTABLE_PATCH.name).read_bytes()),
                    "可移植 I/O 补丁与冻结清单不符")
        libs = [v for path in manifest["libraries"] for v in ("--library",str(inputs/path))]
        binaries = {"jvm":[str(java),"-Xmx128m","-jar",str(jar)],"rust":[str(rust)]}
        def entry(item):
            i,name = item
            results={}
            for side,command in binaries.items():
                directory=Path(stage)/"runs"/str(i)/side
                directory.mkdir(parents=True)
                results[side]=outcome(execute(command+libs+[str(inputs/name)], directory, timeout=45, output_limit=4_194_304))
            jvm, rust = results["jvm"], results["rust"]
            fields = ("exit_code", "reported", "stdout_sha256", "stderr_sha256")
            same_result = (all(v["limit"] is None and v["utf8_valid"] for v in results.values())
                           and all(jvm[k] == rust[k] for k in fields))
            print(name, {k:v["reported"] for k,v in results.items()}, flush=True)
            return dict(program=name, classification=classification(name), sha256=hashes[name],
                        same_result=same_result, results=results)
        with ThreadPoolExecutor(max_workers=3) as executor:
            rows=list(executor.map(entry,enumerate(manifest["programs"])))
        stable=(source_digests()==sources and json.loads(current_manifest().read_bytes())==snapshot and
                verify_suite(suite)==manifest and sha(reference.read_bytes())==reference_sha and
                all(sha((inputs/name).read_bytes()) == value for name,value in hashes.items()) and
                all(sha(p.read_bytes())==h for p,h in artifacts.items()))
    groups={}
    for group in sorted({r["classification"] for r in rows}):
        subset=[r for r in rows if r["classification"]==group]
        groups[group]={"programs":len(subset),**{side:sum(r["results"][side]["passed"] for r in subset) for side in binaries}}
    differences = [r["program"] for r in rows if not r["same_result"]]
    result=dict(success=stable and all(s["passed"] for r in rows for s in r["results"].values()),
                parity_verified=stable and not differences, differences=differences,
                completed=stable,tests=len(rows),scope="29 个冻结入口逐项执行。独立入口、聚合、上游无效入口分别统计。",
                execution=context(),revision=snapshot["base_commit"],archive_sha256=snapshot["archive_sha256"],
                variant="portable-io" if portable_io else "upstream", changed_files=edits,
                portable_patch_sha256=patch_sha, suite_commit=manifest["commit"],reference_sha256=reference_sha,source_digests=sources,
                artifacts={str(p):h for p,h in artifacts.items()},totals=groups,results=rows)
    with output.open("x") as f:
        json.dump(result,f,ensure_ascii=False,indent=2)
    print(groups,flush=True)
    return 0 if result["success"] else 1


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report",required=True,type=Path)
    parser.add_argument("--reference",type=Path,help="当前冻结版本的 JUnit 报告，默认使用同批次的参考制品")
    parser.add_argument("--portable-io",action="store_true",help="在套件副本中应用当前 JVM 冻结的可移植 I/O 测试补丁")
    args=parser.parse_args()
    sys.exit(run(args.report,args.reference,args.portable_io))
