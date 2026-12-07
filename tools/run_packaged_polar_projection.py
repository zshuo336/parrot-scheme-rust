"""从离线源码 SDK 构建 CLI，验证极端极坐标程序和迁移方法。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from evidence_context import context
from run_update_regression import source_digests

ROOT = (Path.home() / 'parrot/lang/scheme')

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", required=True)
    parser.add_argument("--attempt", required=True, type=int)
    args = parser.parse_args()
    batch = args.batch
    assert Path.cwd() == ROOT and re.fullmatch("[a-z0-9-]+", batch)
    evidence = ROOT / "docs/evidence"
    assert args.attempt > 0
    output = evidence / (batch+f"-packaged-r{args.attempt:02d}.json")
    archive = ROOT / "dist" / ("parrot-scheme-"+batch+"-sdk.tar.gz")
    assert not output.exists() and not archive.exists()
    license_file = ROOT / "docs/progress/evidence" / (batch+"-license") / "raw.json"
    junit_file = evidence / (batch+"-junit.json")
    junit = json.loads(junit_file.read_bytes())
    jar = ROOT / ".env/jvm-review" / (batch+"-junit") / "scheme-cli.jar"
    assert junit["success"] and any(s["exit_code"] == 0 and "-Dcli.jar="+str(jar) in s["command"] for s in junit["steps"])
    corpus = ROOT / "compat/polar-projection-cases.json"
    cases = json.loads(corpus.read_bytes())["cases"]
    before = source_digests()
    report = dict(success=False, execution=context(), source_digests=before, cases=[], steps=[],
                  junit_sha256=digest(junit_file), jar_sha256=digest(jar), corpus_sha256=digest(corpus),
                  tool_sha256=digest(Path(__file__)), license_sha256=digest(license_file))

    def run(argv, cwd, env=None):
        result = subprocess.run(list(map(str,argv)), cwd=cwd, env=env, capture_output=True, timeout=900)
        report["steps"].append(dict(argv=result.args, cwd=str(cwd), code=result.returncode,
                                    stdout=result.stdout.decode(), stderr=result.stderr.decode()))
        result.check_returncode()
        return result

    try:
        with tempfile.TemporaryDirectory(dir=ROOT/".env") as tmp:
            work = Path(tmp)
            first, second = work/"first.tar.gz", work/"second.tar.gz"
            for target in (first,second):
                run(["bash","tools/build_source_sdk.sh",license_file,target], ROOT)
            assert digest(first) == digest(second)
            run(["tar","-xzf",first,"-C",work], ROOT)
            kit = work/"parrot-scheme-sdk"
            assert all(digest(kit/k) == v for k,v in before.items())
            cache = work/"cargo"
            cache.mkdir()
            env = dict(os.environ, CARGO_TARGET_DIR=str(work/"target"), CARGO_HOME=str(cache),
                       CARGO_INCREMENTAL="0", CARGO_PROFILE_TEST_DEBUG="0", CARGO_PROFILE_DEV_DEBUG="0")
            run(["cargo","build","--release","--locked","--offline","--bin","parrot-scheme-rust"], kit, env)
            cli = work/"target/release/parrot-scheme-rust"
            test = "java_numeric_representation::polar_projection_scales_before_rounding_extreme_exact_inputs"
            for flags in ([],["--no-default-features"]):
                result = run(["cargo","test","--offline","--locked","-p","parrot-scheme-rust",*flags,"--test","java_runtime",test,"--","--exact"],kit,env)
                assert ("test "+test+" ... ok").encode() in result.stdout and b"1 passed; 0 failed; 0 ignored;" in result.stdout
            for case in cases:
                expected = (case["expect"]["values"][0]+"\n").encode()
                script = work/(case["id"].split("/")[-1]+".ss")
                script.write_text(case["program"],encoding="utf-8")
                row = {"id":case["id"], "expected":expected.hex(), "program_sha256":digest(script)}
                report["cases"].append(row)
                for name, command in (("java",["java","-jar",jar]),("rust",[cli])):
                    result = run([*command,script],work,env)
                    row[name] = dict(stdout=result.stdout.hex(),stderr=result.stderr.hex(),code=result.returncode)
                    assert result.stdout == expected and not result.stderr, (name,case["id"],result.stdout,result.stderr)
            assert not (cache/"registry/src").exists() and before == source_digests()
            os.link(first, archive)
            report.update(success=True, tests=len(cases)+2, source_unchanged=True,
                          archive=str(archive.relative_to(ROOT)), archive_sha256=digest(archive),
                          second_archive_sha256=digest(second), binary_sha256=digest(cli), migrated_test=test)
    finally:
        with output.open("x") as stream:
            json.dump(report,stream,ensure_ascii=False,indent=2)
    print(report["archive_sha256"],report["archive"])

if __name__ == "__main__":
    main()
