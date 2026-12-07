"""为包外宿主加载候选的本地依赖并核对 Cargo 的实际解析结果。"""
import json
from pathlib import Path
import tomllib


def expected_manifests(candidate):
    candidate = candidate.resolve(strict=True)
    with (candidate / "Cargo.toml").open("rb") as stream:
        patches = tomllib.load(stream).get("patch", {}).get("crates-io", {})
    policy = candidate / ".cargo/scheme-dependencies.toml"
    if policy.is_file():
        with policy.open("rb") as stream:
            if tomllib.load(stream).get("patch", {}).get("crates-io", {}) != patches:
                raise ValueError("候选的依赖补丁清单与工作区不同")
    manifests = {"parrot-scheme-rust": candidate / "crates/scheme/Cargo.toml"}
    for name, entry in patches.items():
        directory = (candidate / entry["path"]).resolve(strict=True)
        directory.relative_to(candidate)
        manifests[name] = directory / "Cargo.toml"
    return manifests


def configure_consumer(candidate, consumer):
    manifests = expected_manifests(candidate)
    config = []
    vendor = (candidate / "vendor").resolve()
    if vendor.is_dir():
        config.extend(('[source.crates-io]', 'replace-with = "sdk-vendor"',
                       '[source.sdk-vendor]', 'directory = ' + json.dumps(str(vendor))))
    patches = [(name, path.parent) for name, path in manifests.items() if name != "parrot-scheme-rust"]
    if patches:
        config.append("[patch.crates-io]")
        for name, directory in patches:
            config.append(f'{json.dumps(name)} = {{ path = {json.dumps(str(directory))} }}')
    if config:
        directory = consumer / ".cargo"
        directory.mkdir(exist_ok=True)
        with (directory / "config.toml").open("x") as stream:
            stream.write("\n".join(config) + "\n")
    return manifests


def resolved_manifests(metadata, expected):
    resolved = {}
    reachable = {node["id"] for node in metadata["resolve"]["nodes"]}
    for package in metadata["packages"]:
        name = package["name"]
        if name not in expected or package["id"] not in reachable:
            continue
        actual = Path(package["manifest_path"])
        if name in resolved or package["source"] is not None or actual != expected[name]:
            raise ValueError(f"宿主依赖 {name} 的实际来源不符：{actual}")
        resolved[name] = str(actual)
    if resolved.keys() != expected.keys():
        raise ValueError("宿主依赖解析缺少 " + ", ".join(sorted(expected.keys() - resolved.keys())))
    return resolved


def check_consumer_receipt(report, candidate, metadata_crate):
    steps = [s for s in report["steps"] if s["command"] == [
        "cargo", "metadata", "--offline", "--locked", "--format-version", "1"]]
    if len(steps) != 1 or steps[0]["exit_code"] != 0:
        raise ValueError("宿主报告缺少唯一成功的离线依赖解析记录")
    expected = expected_manifests(candidate)
    if metadata_crate:
        expected["parrot-scheme-host-metadata"] = candidate / "crates/host-metadata/Cargo.toml"
    actual = resolved_manifests(json.loads(steps[0]["stdout"]), expected)
    if actual != report["resolved_manifests"]:
        raise ValueError("宿主依赖摘要与 Cargo 原始输出不符")
