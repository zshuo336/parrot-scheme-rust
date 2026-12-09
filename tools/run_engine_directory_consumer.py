"""在独立进程中比对离线 SDK 与正式 JVM 的逐实例文件工作目录。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from evidence_context import context
from jvm_cli_artifacts import current_cli
from run_update_regression import source_digests

ROOT = (Path.home() / 'parrot/lang/scheme')
RUST = """
use parrot_scheme_rust::{Engine, EngineConfig};
use std::{fs, path::Path};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let plan = Path::new(&args[0]);
    let configured = |dir| Engine::new(EngineConfig::default().with_working_directory(dir).unwrap());
    let mut engines = [Engine::new(EngineConfig::default()), configured("left"), configured("right")];
    for entry in args.iter().skip(1) {
        let (index, file) = entry.split_once(':').unwrap();
        let source = fs::read_to_string(plan.join(file)).unwrap();
        let result = engines[index.parse::<usize>().unwrap()].evaluate_named(file, &source).unwrap();
        assert_eq!(result.values.len(), 1);
        println!("{}", result.values[0]);
    }
}
"""
JAVA = """
import java.nio.file.*;
import java.util.*;
import parrot.lang.scheme.*;
public class DirectoryHost {
    static Engine configured(String dir) {
        return new Engine(s -> {}, Map.of(), List.of(), ResourceLimits.DEFAULT, Path.of(dir));
    }
    public static void main(String[] args) throws Exception {
        try (Engine normal = new Engine(); Engine left = configured("left"); Engine right = configured("right")) {
            Engine[] engines = {normal, left, right};
            for (int i=1; i<args.length; i++) {
                String[] entry = args[i].split(":", 2);
                String source = Files.readString(Path.of(args[0], entry[1]));
                System.out.println(engines[Integer.parseInt(entry[0])].evaluate(entry[1], source).value);
            }
        }
    }
}
"""

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def run(command, cwd, env):
    result = subprocess.run(command, cwd=cwd, env=env, text=True, capture_output=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f"{command}: {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout

def observe(base, label, command, env):
    fixture = base / label
    fixture.mkdir()
    for name, value in (("", "30"), ("left", "11"), ("right", "22")):
        directory = fixture/name
        directory.mkdir(exist_ok=True)
        (directory/"shared").write_text(value)
    prefix = "(import (rnrs) (rnrs eval) (for (rnrs) expand)) "
    read = '(call-with-input-file "shared" read)'
    write = '(call-with-output-file "new" (lambda (p) (display %s p))) (call-with-input-file "new" read)'
    cases = [
        (0, "default", read, "30"), (1, "left", read, "11"), (2, "right", read, "22"),
        (1, "write-left", write % 41, "41"), (2, "invisible-left", '(file-exists? "new")', "#f"),
        (2, "write-right", write % 42, "42"),
        (1, "absolute", "(call-with-input-file " + json.dumps(str(fixture/"right/new")) + " read)", "42"),
        (2, "eval", """(eval '(call-with-input-file "new" read) (environment '(rnrs)))""", "42"),
        (1, "macro", """(define-syntax check (lambda (s) (if (= (call-with-input-file "new" read) 41) #'#t #'#f))) (check)""", "#t"),
        (1, "prefix", '(file-exists? "shared/../shared")', "#f"),
        (1, "original-name", '(guard (c ((i/o-filename-error? c) (i/o-error-filename c))) (open-input-file "shared/child"))', '"shared/child"'),
        (1, "delete-left", '(delete-file "new") (file-exists? "new")', "#f"),
        (2, "retain-right", '(call-with-input-file "new" read)', "42"),
        (0, "retain-default", '(list (file-exists? "new") (call-with-input-file "shared" read))', "(#f 30)"),
    ]
    plan = base / (label + "-plan")
    plan.mkdir()
    args = []
    for engine, name, program, _ in cases:
        (plan/(name+".ss")).write_text(prefix + program)
        args.append(f"{engine}:{name}.ss")
    values = run([*command, str(plan), *args], fixture, env).splitlines()
    expected = [v for _, _, _, v in cases]
    assert values == expected, (label, values, expected)
    tree = {str(p.relative_to(fixture)):p.read_text() for p in fixture.rglob("*") if p.is_file()}
    assert tree == {"shared":"30", "left/shared":"11", "right/shared":"22", "right/new":"42"}, tree
    return [name for _, name, _, _ in cases], values, expected, tree

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", required=True)
    parser.add_argument("--sdk-report", type=Path, help="本次验收的 SDK 原始报告，使用当前 JVM 参考")
    parser.add_argument("--historical-reference", action="store_true", help="复现显式选定的旧批次")
    args = parser.parse_args()
    assert Path.cwd() == ROOT and Path(args.batch).name == args.batch
    evidence = ROOT/"docs/evidence"
    batch = args.batch
    before = source_digests()
    if args.historical_reference and args.sdk_report:
        parser.error("旧批次复现按批次名选择 SDK")
    sdk_file = evidence/(batch+"-sdk.json")
    if args.sdk_report:
        sdk_file = args.sdk_report.resolve(strict=True)
        if sdk_file.parent != evidence:
            parser.error("SDK 报告须来自项目的原始证据目录")
    if not args.historical_reference:
        snapshot, junit_file, jar, artifacts = current_cli(ROOT)
    else:
        junit_file = evidence/(batch+"-junit.json")
        jar = ROOT/".env/jvm-review"/(batch+"-junit")/"scheme-cli.jar"
    sdk, junit = (json.loads(p.read_bytes()) for p in (sdk_file, junit_file))
    archive = ROOT/sdk["archive"]
    assert sdk["success"] and sdk["source_digests"] == before and sha(archive) == sdk["archive_sha256"]
    shared = sdk["shared_examples"]
    assert junit["success"] and shared["java_reference_sha256"] == sha(junit_file)
    if not args.historical_reference:
        assert shared["revision"] == snapshot["base_commit"] and shared["archive_sha256"] == snapshot["archive_sha256"]
        assert shared["jar_sha256"] == sha(jar) and shared["cli_artifacts"] == artifacts
    with tempfile.TemporaryDirectory(dir=ROOT/".env") as tmp:
        base = Path(tmp)
        run(["tar", "-xzf", archive, "-C", base], ROOT, os.environ)
        kit = base/"parrot-scheme-sdk"
        assert all(sha(kit/k) == v for k, v in before.items())
        consumer = base/"rust-host"
        (consumer/"src").mkdir(parents=True)
        (consumer/"src/main.rs").write_text(RUST)
        (consumer/"Cargo.toml").write_text('[workspace]\n[package]\nname="directory-host"\nversion="0.1.0"\nedition="2024"\n'
            '[dependencies]\nparrot-scheme-rust={path="../parrot-scheme-sdk/crates/scheme"}\n')
        shutil.copyfile(kit/"Cargo.lock", consumer/"Cargo.lock")
        cache = base/"empty-cache"
        cache.mkdir()
        env = dict(os.environ, CARGO_HOME=str(cache), CARGO_TARGET_DIR=str(base/"target"))
        cargo = ["cargo", "--config", kit/".cargo/config.toml"]
        run([*cargo, "generate-lockfile", "--offline"], consumer, env)
        run([*cargo, "build", "--locked", "--offline"], consumer, env)
        assert not (cache/"registry/src").exists()
        (base/"DirectoryHost.java").write_text(JAVA)
        run(["javac", "-cp", jar, str(base/"DirectoryHost.java")], base, env)
        rust = observe(base, "rust", [base/"target/debug/directory-host"], env)
        java = observe(base, "java", ["java", "-cp", str(jar)+os.pathsep+str(base), "DirectoryHost"], env)
        assert rust == java and before == source_digests()
        report = dict(execution=context(), success=True, source_unchanged=True, source_digests=before,
            cases=rust[0], tests=len(rust[0]), rust=rust[1], java=java[1], expected=rust[2],
            tree=rust[3], same_tree=rust[3]==java[3], archive_sha256=sha(archive), sdk_sha256=sha(sdk_file),
            junit_sha256=sha(junit_file), jar_sha256=sha(jar), tool_sha256=sha(Path(__file__)))
        if not args.historical_reference:
            assert current_cli(ROOT)[3] == artifacts
            report["jvm_archive_sha256"] = snapshot["archive_sha256"]
        with (evidence/(batch+"-consumer.json")).open("x") as output:
            json.dump(report, output, indent=2, ensure_ascii=False)
        print(f"{len(rust[0])} 个步骤及最终文件树一致")

if __name__ == "__main__":
    main()
