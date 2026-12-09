"""从当前 JVM 快照离线构建核心库，并在仓外运行 SDK 文档中的三个嵌入示例。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from zipfile import ZipFile

from current_jvm import ROOT, current_manifest, extract_current
from jvm_cli_artifacts import current_cli, review_receipt


def sha(path):
    return hashlib.file_digest(path.open("rb"), "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True, type=Path, help="离线 Maven 仓库种子")
    parser.add_argument("--maven", required=True, type=Path, help="项目内的 Maven 可执行文件")
    parser.add_argument("--output", required=True, type=Path, help="项目中新的工作目录")
    args = parser.parse_args()
    build_root = Path(os.environ["JAVA_HOME"]).resolve().parent.parent
    if build_root != Path.home() / "parrot/lang/scheme" or Path.cwd() != ROOT:
        parser.error("请通过指定构建机的 env-run.sh 入口执行")
    maven = args.maven.resolve(strict=True)
    seed = args.repository.resolve(strict=True)
    output = args.output.resolve()
    for path in (seed, maven, output):
        path.relative_to(build_root)
    if seed in output.parents or not seed.is_dir():
        parser.error("输出目录须与输入仓库独立")
    output.mkdir(parents=True, exist_ok=False)
    source, snapshot = extract_current(output)
    before = {str(p.relative_to(source)): sha(p) for p in source.rglob("*") if p.is_file()}
    if before != snapshot["files"]:
        raise ValueError("解包源码与当前快照不同")
    identity, _, reference, artifacts = current_cli(build_root, review_receipt(build_root, current_manifest(), "original"))
    if identity != snapshot:
        raise ValueError("参考 CLI 与当前快照不同")

    # 冻结归档将 mtime 归零。Maven 的资源插件以零表示目标缺失。
    # 为构建副本设置固定正时间，以便首次构建包含全部资源。
    for name in before:
        os.utime(source / name, (946684800, 946684800))
    repo = output / "repository"
    shutil.copytree(seed, repo)
    home = output / "maven-home"
    home.mkdir()
    settings = home / "settings.xml"
    settings.write_text("<settings/>\n", encoding="utf-8")
    env = dict(os.environ, MAVEN_OPTS="-Duser.home=" + str(home), MAVEN_USER_HOME=str(home),
               MAVEN_SKIP_RC="true", TZ="UTC")
    args_mvn = [str(maven), "-B", "-ntp", "-o", "-gs", str(settings), "-s", str(settings),
                "-Dmaven.repo.local=" + str(repo)]
    consumer = output / "external-consumer"
    shutil.copytree(source / "examples/embedding", consumer)
    for name, cwd, goals in [
        ("install", source, ["-DskipTests", "clean", "install"]),
        ("consumer", consumer, ["clean", "package", "dependency:copy-dependencies",
                                "-DincludeScope=runtime", "-DoutputDirectory=lib"]),
    ]:
        with (output / (name + ".log")).open("xb") as log:
            subprocess.run(args_mvn + goals, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    core, = (consumer / "lib").glob("parrot-scheme-jvm-*.jar")
    if sha(core) != sha(source / "core/target" / core.name):
        raise ValueError("仓外项目解析了不同的核心库")
    resources = source / "core/src/main/resources"
    with ZipFile(core) as jar:
        for path in resources.rglob("*"):
            if path.is_file() and jar.read(path.relative_to(resources).as_posix()) != path.read_bytes():
                raise ValueError("核心库中的资源与源码不符")
    app, = (consumer / "target").glob("scheme-embedding-*.jar")
    classpath = os.pathsep.join((str(app), str(consumer / "lib/*")))
    outputs = {}
    for name in ("EmbeddingExample", "EmbeddingContracts", "NativeCatalogExample"):
        program = consumer / "src/main/java" / (name + ".java")
        runs = [subprocess.run(["java", "-cp", cp, target], cwd=consumer, env=env, check=True,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
                for cp, target in ((classpath, name), (str(reference), str(program)))]
        actual, expected = runs
        if not actual.stdout or actual.stdout != expected.stdout or actual.stderr or expected.stderr:
            raise ValueError("仓外示例与参考 CLI 的输出不同：" + name)
        outputs[name] = actual.stdout.decode()
    if any(sha(source / k) != v for k, v in before.items()) or any(sha(build_root / k) != v for k, v in artifacts.items()):
        raise ValueError("构建期间冻结源码或参考制品发生变化")
    result = dict(success=True, tests=len(outputs), jvm_commit=snapshot["base_commit"],
                  jvm_archive_sha256=snapshot["archive_sha256"], core_sha256=sha(core),
                  jvm_artifacts=artifacts, results=outputs)
    (output / "report.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
