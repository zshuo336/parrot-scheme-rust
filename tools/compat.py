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
import xml.etree.ElementTree as ET
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', dir=path.parent,
                                         prefix=path.name + '.', delete=False) as stream:
            temporary = Path(stream.name)
            json.dump(data, stream, ensure_ascii=False, indent=2)
            stream.write('\n')
        temporary.replace(path)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def maven_cli_jar(java_root):
    module = ET.parse(java_root / "cli/pom.xml").getroot()
    artifact = module.findtext("{*}artifactId")
    version = module.findtext("{*}version") or module.findtext("{*}parent/{*}version")
    if not artifact or not version:
        raise ValueError("CLI 的 Maven 坐标缺少制品名或版本")
    filename = f"{artifact}-{version}.jar"
    if Path(filename).name != filename:
        raise ValueError("CLI 的 Maven 坐标含有路径分隔符")
    return java_root / "cli/target" / filename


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


def build_java(java_root, baseline, java_home, runtime, manifest=None):
    identity = digest(manifest or ROOT / "compat/java-baseline.json")
    frozen = runtime / identity
    frozen.mkdir(parents=True, exist_ok=True)
    build_root = Path(tempfile.mkdtemp(prefix='build-', dir=frozen))
    source_root = build_root / "sources"
    classes = build_root / "classes"
    classes.mkdir(parents=True, exist_ok=True)
    original_root = java_root if java_root is not None else ROOT / baseline['java_root']
    sources = []
    for relative, expected in baseline["source_files"].items():
        original = original_root / relative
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
        original = ROOT / Path(original)
        if digest(original) != expected:
            raise RuntimeError("Java 依赖变动: " + str(original))
        dependency = build_root / "dependencies" / original.name
        dependency.parent.mkdir(parents=True, exist_ok=True)
        if original.resolve() != dependency.resolve():
            shutil.copyfile(original, dependency)
        if digest(dependency) != expected:
            raise RuntimeError("Java 依赖冻结校验失败")
        dependency_paths.append(str(dependency))
    dependency_cp = os.pathsep.join(dependency_paths)
    command([java_home / "bin/javac", "--release", "11", "-encoding", "UTF-8", "-cp", dependency_cp,
             "-d", classes, *sources, ROOT / "tools/JavaProbe.java"], timeout=120)
    build = {"oracle": "isolated-source-build", "baseline_sha256": identity,
             "build_root": str(build_root.relative_to(ROOT)),
             "effective_source_manifest_sha256": hashlib.sha256(json.dumps(baseline['source_files'], sort_keys=True).encode()).hexdigest(),
             "execution": context(),
             "javac_version": subprocess.run([str(java_home / "bin/javac"), "-version"], capture_output=True, text=True, check=True).stdout.strip(),
             "classes": {str(p.relative_to(classes)): digest(p) for p in sorted(classes.rglob("*")) if p.is_file()}}
    write_json(build_root / 'build.json', build)
    write_json(ROOT / "docs/evidence/java-source-build.json", build)
    return str(classes) + os.pathsep + dependency_cp, build, source_root


def command(argv, timeout=20, *, cwd=ROOT):
    result = subprocess.run([str(a) for a in argv], cwd=cwd, text=True, capture_output=True, timeout=timeout)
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


def index_cases(cases):
    indexed = {}
    for case in cases:
        identity = case["id"]
        if identity in indexed:
            raise ValueError("用例 ID 重复: " + identity)
        indexed[identity] = case
    return indexed


def bind_corpus(indexed, previous, additions, revisions=None):
    """将已验程序的四项输出以及新增程序的独立预期绑定到本次对照。"""
    old = index_cases(previous["cases"])
    revisions = revisions or {}
    if not revisions.keys() <= old.keys():
        raise ValueError("修订涉及未知历史程序")
    if (previous["failed"] or not previous["unchanged_during_verification"]
            or len(old) != previous["total"] or len(old) != previous["passed"]):
        raise ValueError("历史对照批次不完整")
    if old.keys() & additions.keys() or indexed.keys() != old.keys() | additions.keys():
        raise ValueError("语料增删与登记不符")
    isolated = {key for key, case in indexed.items() if case.get("file_workspace")}
    if isolated & old.keys() != set(previous["isolated_cases"]):
        raise ValueError("既有程序的工作目录隔离范围变化")
    expected = {}
    for key, case in indexed.items():
        if key in old:
            row = old[key]
            if not row["passed"] or row["java"] != row["rust"] or case["program"] != row["program"]:
                raise ValueError("历史程序或通过记录不符: " + key)
            result = row["java"]
            if key in revisions:
                revision = revisions[key]
                if (digest_text(case["program"]) != revision["program_sha256"]
                        or result != revision["before"]):
                    raise ValueError("修订与历史程序或结果不符: " + key)
                result = revision["expect"]
        else:
            item = additions[key]
            if hashlib.sha256(case["program"].encode("utf-8")).hexdigest() != item["program_sha256"]:
                raise ValueError("新增程序摘要不符: " + key)
            result = item["expect"]
        if case.get("expect", result) != result or case.get("stdout", result["output"]) != result["output"]:
            raise ValueError("文件中的显式期望与固定预期不符: " + key)
        expected[key] = result
    return expected


def digest_text(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def matches_case(case, java, rust, expected):
    return (java == rust and java == expected.get(case["id"], java)
            and java == case.get("expect", java) and java["output"] == case.get("stdout", java["output"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--java-root", type=Path)
    parser.add_argument("--historical-reference", action="store_true", help="按指定的旧基线与补丁复现实验")
    parser.add_argument("--deterministic-reference", action="store_true", help="对当前上游应用已批准的参考补丁")
    parser.add_argument("--frozen", action="store_true", help="校验并使用项目内冻结源码和依赖，不访问原 Java 路径")
    parser.add_argument("--java-home", type=Path, required=True)
    parser.add_argument("--maven-repo", type=Path, default=Path.home() / ".m2/repository")
    parser.add_argument("--freeze", action="store_true", help="显式更新冻结基线")
    parser.add_argument("--full", action="store_true", help="额外运行 Java 全部 R6RS JSON 用例；任何差异导致非零退出")
    parser.add_argument("--snapshot-only", action="store_true", help="只冻结源码索引，不编译或运行；必须同时指定 --freeze")
    parser.add_argument("--java-patch", type=Path, help="显式修正版参考补丁；仅与--frozen使用，原冻结树不变")
    parser.add_argument("--runtime-update", action="store_true", help="在确定性数学参考上应用运行时增量")
    parser.add_argument("--report", type=Path, help="将结果写入新的独立证据批次")
    parser.add_argument("--reader-update", action="store_true", help="追加 11 月 27 日 Reader 增量")
    parser.add_argument("--inline-scalar", action="store_true", help="追加 12 月 1 日标量转义和回调端口对照")
    parser.add_argument("--port-read-all", action="store_true", help="在标量转义基线上加入自定义端口首次 EOF 与容量边界")
    parser.add_argument("--executor-pause", action="store_true", help="在端口基线上纳入核心执行器暂停与恢复")
    parser.add_argument("--sparse-symbols", action="store_true", help="使用最新符号打印与端口往返参考")
    parser.add_argument("--division-limits", action="store_true", help="使用最新精确除法参考并核对九个边界程序")
    parser.add_argument("--scalar-ports", action="store_true", help="使用标量、输入端口和整数边界参考及专项程序")
    parser.add_argument("--power-parity", action="store_true", help="使用精确指数奇偶性参考及幂边界程序")
    parser.add_argument("--duplex-ports", action="store_true", help="使用双向端口参考及位置恢复程序")
    parser.add_argument("--rationalize-wide", action="store_true", help="核对 rationalize 宽区间与返回值")
    parser.add_argument("--temporary-eof", action="store_true", help="核对临时 EOF 的窥视、消费和位置恢复")
    parser.add_argument("--native-eol", action="store_true", help="核对宿主原生换行")
    parser.add_argument("--file-redirection", action="store_true", help="对照嵌套重定向的返回值、异常和端口身份")
    parser.add_argument("--directory-suffix", action="store_true", help="核对文件名末尾的目录分隔符及空路径")
    parser.add_argument("--nondirectory-prefix", action="store_true", help="核对文件存在性查询遇到非目录前缀时的行为")
    parser.add_argument("--working-directory", action="store_true", help="使用具有 Engine 宿主工作目录的语言参考")
    parser.add_argument("--polar-projection", action="store_true", help="使用修正极端极坐标投影后的数学参考")
    parser.add_argument("--blocked-file-operations", action="store_true", help="核对非目录前缀的打开与删除条件")
    parser.add_argument("--inverse-circular", action="store_true", help="包含实数反三角函数与精确偏移修订")
    parser.add_argument("--ordered-traversal", action="store_true", help="包含顺序遍历与续延重入修订")
    parser.add_argument("--binary32-rounding", action="store_true", help="包含精确有理数写入单精度字节向量的修订")
    parser.add_argument("--collection-range", action="store_true", help="包含现有集合的索引与字段宽度修订")
    parser.add_argument("--string-append-scalar", action="store_true", help="包含字符串追加标量上限及其完整参考链")
    parser.add_argument("--language-update", action="store_true", help="包含 12 月 4 日语言修订、修正参考及共享程序")
    parser.add_argument("--port-range", action="store_true", help="包含端口读取计数、结果上限及首次 EOF 的共享程序")
    parser.add_argument("--equal-periods", action="store_true", help="加入不同周期循环对象比较与哈希查询")
    parser.add_argument("--cons-star", action="store_true", help="加入长参数 cons* 的结果与对象身份验证")
    args = parser.parse_args()
    current = not args.historical_reference
    current_math = None
    if args.deterministic_reference and not current:
        parser.error("当前修正清单与历史参考不可同时选择")
    if current:
        if args.java_root or args.java_patch or args.freeze or args.snapshot_only:
            parser.error("当前参考由 compat/current-jvm-source.json 指定，冻结用 tools/current_jvm.py")
        args.frozen = True
    args.java_home = args.java_home.resolve()
    args.cons_star |= args.equal_periods
    args.port_range |= args.cons_star
    args.language_update |= args.port_range
    args.string_append_scalar |= args.language_update
    args.collection_range |= args.string_append_scalar
    args.binary32_rounding |= args.collection_range
    args.ordered_traversal |= args.binary32_rounding
    args.inverse_circular |= args.ordered_traversal
    args.blocked_file_operations |= args.inverse_circular
    args.polar_projection |= args.blocked_file_operations
    args.working_directory |= args.polar_projection
    args.nondirectory_prefix |= args.working_directory
    args.directory_suffix |= args.nondirectory_prefix
    args.file_redirection |= args.directory_suffix
    args.native_eol |= args.file_redirection
    args.temporary_eof |= args.native_eol
    args.rationalize_wide |= args.temporary_eof
    args.duplex_ports |= args.rationalize_wide
    args.power_parity |= args.duplex_ports
    args.scalar_ports |= args.power_parity
    args.division_limits |= args.scalar_ports
    args.sparse_symbols |= args.division_limits
    args.executor_pause |= args.sparse_symbols
    args.port_read_all |= args.executor_pause
    args.inline_scalar |= args.port_read_all
    args.reader_update |= args.inline_scalar
    if args.reader_update:
        args.runtime_update = True
    if args.runtime_update and (not args.frozen or args.java_patch or args.snapshot_only):
        parser.error('--runtime-update 需要单独搭配 --frozen')
    if args.report:
        target = (ROOT / args.report).resolve()
        target.relative_to(ROOT / 'docs/evidence')
        if target.exists():
            parser.error('证据批次已存在')
    if args.java_patch and not args.frozen:
        parser.error('--java-patch必须与--frozen使用')
    if args.snapshot_only and not args.freeze:
        parser.error("--snapshot-only 必须与 --freeze 同时使用")
    from run_update_regression import source_digests
    language_sources = source_digests(ROOT)
    rust_sources = {name: sha for name, sha in language_sources.items() if name.startswith('crates/')}
    harness_paths = [ROOT / p for p in ["tools/compat.py", "tools/run_update_regression.py", "tools/JavaProbe.java", "compat/language.json", "compat/pending.json", "Cargo.toml", "Cargo.lock"]]
    harness = {str(p.relative_to(ROOT)): digest(p) for p in harness_paths}
    manifest = ROOT / "compat/java-baseline.json"
    if args.frozen:
        if args.freeze or args.java_root:
            parser.error("--frozen 不可与 --freeze 或 --java-root 同时使用")
        baseline = json.loads(manifest.read_text())
    else:
        if args.java_root is None:
            parser.error("必须选择 --frozen 或 --java-root")
        jar = maven_cli_jar(args.java_root)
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
    reference_patch = None
    java_root = args.java_root
    if current:
        from current_jvm import CONFIG, current_manifest, extract_current
        manifest = current_manifest()
        java_root, source_snapshot = extract_current(runtime)
        effective = source_snapshot['files']
        if args.deterministic_reference:
            from current_jvm import apply_math_reference, math_recipe_path, reference_inputs
            current_math, effective = apply_math_reference(java_root, effective)
            patches, _ = reference_inputs(ROOT, current_math, source_snapshot['files'])
            harness_paths.extend([math_recipe_path(), *patches])
        baseline = dict(baseline, java_root=str(java_root), source_files=effective)
        harness_paths.extend([CONFIG, manifest, ROOT / "tools/current_jvm.py"])
    elif args.java_patch or args.runtime_update:
        from jvm_reference_patch import prepare
        import uuid
        destination = ROOT / '.env/jvm-reference' / uuid.uuid4().hex / 'sources'
        if args.runtime_update:
            from jvm_runtime_update import prepare_update
            reference_patch = prepare_update(destination, reader_update=args.reader_update, inline_scalar=args.inline_scalar,
                                             port_read_all=args.port_read_all, executor_pause=args.executor_pause,
                                             sparse_symbols=args.sparse_symbols, division_limits=args.division_limits,
                                             scalar_ports=args.scalar_ports, power_parity=args.power_parity,
                                             duplex_ports=args.duplex_ports, rationalize_wide=args.rationalize_wide,
                                             temporary_eof=args.temporary_eof, native_eol=args.native_eol,
                                             file_redirection=args.file_redirection, directory_suffix=args.directory_suffix,
                                             nondirectory_prefix=args.nondirectory_prefix,
                                             working_directory=args.working_directory, polar_projection=args.polar_projection,
                                             blocked_file_operations=args.blocked_file_operations, inverse_circular=args.inverse_circular,
                                             ordered_traversal=args.ordered_traversal, binary32_rounding=args.binary32_rounding,
                                             collection_range=args.collection_range, string_append_scalar=args.string_append_scalar,
                                             language_update=args.language_update, port_range=args.port_range, cons_star=args.cons_star, equal_periods=args.equal_periods)
            harness_paths.extend(ROOT / name for name in [
                'tools/jvm_runtime_update.py', 'compat/jvm-runtime-upstream-20261126.json',
                'patches/jvm/runtime-upstream-20261126.patch'])
            if args.reader_update:
                harness_paths.extend([ROOT / 'compat/jvm-reader-upstream-20261127.json',
                                      ROOT / 'compat/reader-dot-cases.json',
                                      ROOT / reference_patch['reader_delta']['patch']])
            if args.inline_scalar:
                harness_paths.extend([ROOT / 'compat/jvm-reader-inline-scalar-20261201.json',
                                      ROOT / 'compat/reader-inline-scalar-cases.json',
                                      ROOT / reference_patch['inline_scalar_delta']['patch']])
            if args.port_read_all:
                port_delta = reference_patch['port_read_all_delta']
                harness_paths.extend([ROOT / 'compat/jvm-custom-port-read-all-20261201.json', ROOT / port_delta['patch']])
            if args.executor_pause:
                executor_delta = reference_patch['executor_pause_delta']
                harness_paths.extend([ROOT / 'compat/jvm-core-executor-pause-20261201.json', ROOT / executor_delta['patch']])
            if args.sparse_symbols:
                sparse_delta = reference_patch['sparse_symbol_delta']
                harness_paths.extend([ROOT / 'compat/jvm-sparse-symbol-20261202.json', ROOT / sparse_delta['patch'],
                                      ROOT / 'compat/sparse-symbol-cases.json'])
            if args.division_limits:
                division_delta = reference_patch['division_limits_delta']
                harness_paths.extend([ROOT / 'compat/jvm-exact-division-20261202.json', ROOT / division_delta['patch'],
                                      ROOT / 'compat/exact-division-cases.json'])
            if args.scalar_ports:
                scalar_delta = reference_patch['scalar_ports_delta']
                harness_paths.extend([ROOT / 'compat/jvm-scalar-ports-20261202.json', ROOT / scalar_delta['patch'],
                                      ROOT / 'compat/scalar-port-cases.json'])
            if args.power_parity:
                power_delta = reference_patch['power_parity_delta']
                harness_paths.extend([ROOT / 'compat/jvm-power-parity-20261202.json', ROOT / power_delta['patch'],
                                      ROOT / 'compat/power-parity-cases.json'])
            if args.duplex_ports:
                duplex_delta = reference_patch['duplex_ports_delta']
                harness_paths.extend([ROOT / 'compat/jvm-duplex-ports-20261202.json', ROOT / duplex_delta['patch'],
                                      ROOT / 'compat/duplex-port-cases.json'])
            if args.rationalize_wide:
                rationalize_delta = reference_patch['rationalize_wide_delta']
                harness_paths.extend([ROOT / 'compat/jvm-rationalize-wide-20261202.json',
                                      ROOT / rationalize_delta['patch'], ROOT / 'compat/rationalize-wide-cases.json'])
            if args.temporary_eof:
                eof_delta = reference_patch['temporary_eof_delta']
                harness_paths.extend([ROOT / 'compat/jvm-temporary-eof-20261202.json',
                                      ROOT / eof_delta['patch'], ROOT / 'compat/temporary-eof-cases.json'])
            if args.native_eol:
                eol_delta = reference_patch['native_eol_delta']
                harness_paths.extend([ROOT / 'compat/jvm-native-eol-20261202.json', ROOT / eol_delta['patch'],
                                      ROOT / 'compat/native-eol-cases.json'])
            if args.file_redirection:
                redirect_delta = reference_patch['file_redirection_delta']
                harness_paths.extend([ROOT / 'compat/jvm-file-redirection-20261202.json', ROOT / redirect_delta['patch'],
                                      ROOT / 'compat/file-redirection-cases.json'])
            if args.directory_suffix:
                suffix_delta = reference_patch['directory_suffix_delta']
                harness_paths.extend([ROOT / 'compat/jvm-directory-suffix-20261202.json', ROOT / suffix_delta['patch'],
                                      ROOT / 'compat/directory-suffix-cases.json'])
            if args.nondirectory_prefix:
                prefix_delta = reference_patch['nondirectory_prefix_delta']
                harness_paths.extend([ROOT / 'compat/jvm-nondirectory-prefix-20261203.json', ROOT / prefix_delta['patch'],
                                      ROOT / 'compat/nondirectory-prefix-cases.json'])
            if args.working_directory:
                directory_delta = reference_patch['working_directory_delta']
                harness_paths.extend([ROOT / 'compat/jvm-engine-working-directory-20261203.json', ROOT / directory_delta['patch']])
            if args.polar_projection:
                polar_delta = reference_patch['polar_projection_delta']
                harness_paths.extend([ROOT / 'compat/jvm-polar-projection-20261203.json', ROOT / polar_delta['patch'],
                                      ROOT / 'compat/polar-projection-cases.json'])
            if args.blocked_file_operations:
                blocked_delta = reference_patch['blocked_file_operations_delta']
                harness_paths.extend([ROOT / 'compat/jvm-blocked-file-operations-20261203.json', ROOT / blocked_delta['patch'],
                                      ROOT / 'compat/blocked-file-operation-cases.json'])
            later_inputs = []
            for name in ('inverse_circular', 'ordered_traversal', 'binary32_rounding', 'collection_range', 'string_append_scalar'):
                if getattr(args, name):
                    delta = reference_patch[name + '_delta']
                    later_inputs.extend([ROOT / 'compat' / ('jvm-' + name.replace('_', '-') + '-20261203.json'),
                                         ROOT / delta['patch']])
            if args.language_update:
                language_delta = reference_patch['language_update_delta']
                later_inputs.extend([ROOT / 'compat/jvm-language-update-20261204.json', ROOT / language_delta['patch']])
                later_inputs.extend(ROOT / case['path'] for case in language_delta['shared_cases'].values())
            if args.port_range:
                range_delta = reference_patch['port_range_delta']
                later_inputs.extend([ROOT / 'compat/jvm-port-range-20261204.json', ROOT / range_delta['patch']])
                later_inputs.extend(ROOT / case['path'] for case in range_delta['shared_cases'].values())
            if args.cons_star:
                cons_delta = reference_patch['cons_star_delta']
                later_inputs.extend([ROOT / 'compat/jvm-cons-star-20261204.json', ROOT / cons_delta['patch']])
                later_inputs.extend(ROOT / case['path'] for case in cons_delta['shared_cases'].values())
            if args.equal_periods:
                equality_delta = reference_patch['equal_periods_delta']
                later_inputs.extend([ROOT / 'compat/jvm-equal-periods-20261204.json', ROOT / equality_delta['patch']])
                later_inputs.extend(ROOT / case['path'] for case in equality_delta['shared_cases'].values())
            harness_paths.extend(later_inputs)
        else:
            reference_patch = prepare(args.java_patch, destination)
        java_root = Path(reference_patch['source_root'])
        baseline = dict(baseline, source_files=reference_patch['source_digests'])
        runtime = runtime / reference_patch['patch_sha256']
        if args.runtime_update:
            runtime = runtime / reference_patch['runtime_delta']['patch_sha256']
        if args.reader_update:
            runtime = runtime / reference_patch['reader_delta']['patch_sha256']
        if args.inline_scalar:
            runtime = runtime / reference_patch['inline_scalar_delta']['patch_sha256']
        harness_paths.extend([ROOT / reference_patch['patch'], ROOT / 'tools/jvm_reference_patch.py'])
        harness = {str(p.relative_to(ROOT)): digest(p) for p in harness_paths}
        if args.port_read_all:
            runtime = runtime / port_delta['patch_sha256']
        if args.executor_pause:
            runtime = runtime / executor_delta['patch_sha256']
        if args.sparse_symbols:
            runtime = runtime / sparse_delta['patch_sha256']
        if args.division_limits:
            runtime = runtime / division_delta['patch_sha256']
        if args.scalar_ports:
            runtime = runtime / scalar_delta['patch_sha256']
        if args.power_parity:
            runtime = runtime / power_delta['patch_sha256']
        if args.duplex_ports:
            runtime = runtime / duplex_delta['patch_sha256']
        if args.rationalize_wide:
            runtime = runtime / rationalize_delta['patch_sha256']
        if args.temporary_eof:
            runtime = runtime / eof_delta['patch_sha256']
        if args.native_eol:
            runtime = runtime / eol_delta['patch_sha256']
        if args.file_redirection:
            runtime = runtime / redirect_delta['patch_sha256']
        if args.directory_suffix:
            runtime = runtime / suffix_delta['patch_sha256']
        if args.nondirectory_prefix:
            runtime = runtime / prefix_delta['patch_sha256']
        if args.working_directory:
            runtime = runtime / directory_delta['patch_sha256']
        if args.polar_projection:
            runtime = runtime / polar_delta['patch_sha256']
        if args.blocked_file_operations:
            runtime = runtime / blocked_delta['patch_sha256']
        if args.inverse_circular:
            runtime = runtime / hashlib.sha256(''.join(harness[str(p.relative_to(ROOT))] for p in later_inputs).encode()).hexdigest()
    java_cp, java_build, frozen_sources = build_java(java_root, baseline, args.java_home, runtime, manifest)
    if current:
        config = json.loads(CONFIG.read_bytes())
        cases = json.loads((ROOT / "compat/language.json").read_bytes())["cases"]
        expected = {}
        corpus_ref = {"upstream": source_snapshot["upstream"], "revision": source_snapshot["base_commit"],
                      "archive_sha256": source_snapshot["archive_sha256"]}
        current_full = args.full
        corpus = ROOT / config["regression_corpus"]
        if digest(corpus) != config["regression_corpus_sha256"]:
            raise ValueError("独立回归程序的来源摘要不匹配")
        prior = json.loads(corpus.read_bytes())
        isolated = set(prior["isolated_cases"])
        harness_paths.append(corpus)
        corpus_ref["regression_corpus_sha256"] = config["regression_corpus_sha256"]
        if current_full:
            cases = []
            for row in prior["cases"]:
                if not row["id"].startswith("java/"):
                    cases.append({"id": row["id"], "program": row["program"],
                                  "file_workspace": row["id"] in isolated})
                    expected[row["id"]] = row["java"]
            for path in sorted((frozen_sources / "testkit/r6rs").glob("*.json")):
                for case in json.loads(path.read_bytes())["cases"]:
                    cases.append(dict(case, id=f"java/{path.stem}/{case['id']}"))
            index_cases(cases)
        else:
            # 基础集规定要执行哪些程序。当前快照的语料规定这批程序的语义。
            foundation = index_cases(cases)
            catalog = index_cases(prior["cases"])
            cases = []
            for name in foundation:
                if name not in catalog:
                    raise ValueError("当前快照的语料缺少基础程序: " + name)
                row = catalog[name]
                cases.append(dict(id=name, program=row["program"], expect=row["java"],
                                  file_workspace=name in isolated))
        harness = {str(p.relative_to(ROOT)): digest(p) for p in harness_paths}
    else:
        cases = json.loads((ROOT / "compat/language.json").read_text())["cases"]
        if args.reader_update:
            cases.extend(json.loads((ROOT / 'compat/reader-dot-cases.json').read_text())['cases'])
        if args.inline_scalar:
            cases.extend(json.loads((ROOT / 'compat/reader-inline-scalar-cases.json').read_text())['cases'])
        if args.port_read_all:
            for name, expected in port_delta['cases'].items():
                fixture = ROOT / 'crates/scheme/tests/fixtures/read_all' / (name + '.ss')
                cases.append(dict(id='custom-port-read-all/' + name, program=fixture.read_text(),
                                  expect=dict(output='', values=[expected], error=None, exit_status=None)))
        if args.sparse_symbols:
            cases.extend(json.loads((ROOT / 'compat/sparse-symbol-cases.json').read_text())['cases'])
        if args.division_limits:
            cases.extend(json.loads((ROOT / 'compat/exact-division-cases.json').read_text())['cases'])
        if args.scalar_ports:
            cases.extend(json.loads((ROOT / 'compat/scalar-port-cases.json').read_text())['cases'])
        if args.power_parity:
            cases.extend(json.loads((ROOT / 'compat/power-parity-cases.json').read_text())['cases'])
        if args.duplex_ports:
            cases.extend(json.loads((ROOT / 'compat/duplex-port-cases.json').read_text())['cases'])
        if args.rationalize_wide:
            cases.extend(json.loads((ROOT / 'compat/rationalize-wide-cases.json').read_text())['cases'])
        if args.temporary_eof:
            cases.extend(json.loads((ROOT / 'compat/temporary-eof-cases.json').read_text())['cases'])
        if args.native_eol:
            cases.extend(json.loads((ROOT / 'compat/native-eol-cases.json').read_text())['cases'])
        if args.file_redirection:
            cases.extend(json.loads((ROOT / 'compat/file-redirection-cases.json').read_text())['cases'])
        if args.directory_suffix:
            cases.extend(json.loads((ROOT / 'compat/directory-suffix-cases.json').read_text())['cases'])
        if args.nondirectory_prefix:
            cases.extend(json.loads((ROOT / 'compat/nondirectory-prefix-cases.json').read_text())['cases'])
        if args.polar_projection:
            cases.extend(json.loads((ROOT / 'compat/polar-projection-cases.json').read_text())['cases'])
        if args.blocked_file_operations:
            update = json.loads((ROOT / 'compat/blocked-file-operation-cases.json').read_text())
            for identity, values in update['revised_values'].items():
                previous, = (case for case in cases if case['id'] == identity)
                previous['expect']['values'] = values
            cases.extend(update['cases'])
        if args.language_update:
            shared = dict(language_delta['shared_cases'])
            if args.port_range:
                shared.update(range_delta['shared_cases'])
            if args.cons_star:
                shared.update(cons_delta['shared_cases'])
            if args.equal_periods:
                shared.update(equality_delta['shared_cases'])
            for identity, case in shared.items():
                path = ROOT / case['path']
                if digest(path) != case['program_sha256']:
                    raise ValueError('共享程序与语言更新清单不符: ' + identity)
                cases.append(dict(id=identity, program=path.read_text(encoding='utf-8'), expect=case['expect']))
        if args.full:
            cases.extend(json.loads((ROOT / "compat/pending.json").read_text())["cases"])
            for path in sorted((frozen_sources / "testkit/r6rs").glob("*.json")):
                for case in json.loads(path.read_text())["cases"]:
                    cases.append(dict(case, id=f"java/{path.stem}/{case['id']}"))
        indexed = index_cases(cases)
        expected = {}
        corpus_ref = None
        current_full = args.string_append_scalar and args.full
        if current_full:
            contract_path = ROOT / "compat/string-append-full-corpus.json"
            contract = json.loads(contract_path.read_bytes())
            previous_path = ROOT / contract["previous_report"]
            previous_bytes = previous_path.read_bytes()
            if hashlib.sha256(previous_bytes).hexdigest() != contract["previous_sha256"]:
                raise ValueError("历史差分报告摘要不符")
            additions = dict(contract["additions"])
            if args.language_update:
                additions.update(shared)
            revisions = contract.get("revisions", {})
            for key, revision in revisions.items():
                case = indexed[key]
                if case.get("expect", revision["before"]) != revision["before"]:
                    raise ValueError("修订前显式期望不符: " + key)
                case["expect"] = revision["expect"]
            expected = bind_corpus(indexed, json.loads(previous_bytes), additions, revisions)
            corpus_ref = {"contract_sha256": digest(contract_path), "previous_sha256": contract["previous_sha256"],
                          "added_cases": sorted(additions)}
            if revisions:
                corpus_ref["revised_cases"] = sorted(revisions)
            harness_paths.extend([contract_path, previous_path])
            harness.update({str(contract_path.relative_to(ROOT)): corpus_ref["contract_sha256"],
                            str(previous_path.relative_to(ROOT)): corpus_ref["previous_sha256"]})
    target_dir = (ROOT / os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
    if current_full:
        command(["cargo", "build", "--locked", "--offline", "--release", "-p", "parrot-scheme-rust-cli",
                 "--bin", "scheme-probe"], timeout=900)
        probe = target_dir / "release/scheme-probe"
    else:
        command(["cargo", "build", "--offline", "--workspace"])
        probe = target_dir / "debug/scheme-probe"
    probe_sha256 = digest(probe)
    results = []
    with tempfile.TemporaryDirectory(dir=runtime) as temp:
        program = Path(temp) / "case.ss"
        for case in cases:
            program.write_text(case["program"], encoding="utf-8")
            record = {"id": case["id"], "program": case["program"]}
            try:
                for name, argv in (("java", [args.java_home / "bin/java", "-cp", java_cp, "JavaProbe", program]),
                                   ("rust", [probe, program])):
                    if case.get("file_workspace"):
                        with tempfile.TemporaryDirectory(dir=temp) as workspace:
                            record[name] = parse_probe(command(argv, cwd=workspace, timeout=60 if current_full else 20))
                    else:
                        record[name] = parse_probe(command(argv, timeout=60 if current_full else 20))
                record["passed"] = matches_case(case, record["java"], record["rust"], expected)
                if not record["passed"] and case["id"] in expected:
                    record["expected"] = expected[case["id"]]
            except (subprocess.TimeoutExpired, ValueError, RuntimeError) as error:
                record["passed"] = False
                record["harness_error"] = str(error)
            results.append(record)
            print(("通过 " if record["passed"] else "失败 ") + record["id"], flush=True)
    passed = sum(r["passed"] for r in results)
    parent_unchanged = True
    if current:
        parent_unchanged = (digest(manifest.with_name('input.tar')) == source_snapshot['archive_sha256']
                            and all(digest(java_root / name) == value for name, value in effective.items()))
    if reference_patch:
        from jvm_reference_patch import frozen_unchanged
        parent_unchanged = frozen_unchanged()
    report = {"schema_version": 1, "timestamp": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "execution": context(),
              "baseline_sha256": digest(manifest), "scope": "full" if args.full else "foundation",
              "java_build": java_build,
              "java_reference_patch": reference_patch,
              "current_reference_correction": current_math,
              "parent_frozen_source_unchanged": parent_unchanged,
              "harness": harness,
              "rust_sources": rust_sources,
              "rust_probe_sha256": probe_sha256, "corpus_reference": corpus_ref,
              "isolated_cases": sorted(c["id"] for c in cases if c.get("file_workspace")),
              "source_digests": language_sources,
              "unchanged_during_verification": parent_unchanged and probe_sha256 == digest(probe) and language_sources == source_digests(ROOT) and harness == {str(p.relative_to(ROOT)): digest(p) for p in harness_paths},
              "total": len(results), "passed": passed, "failed": len(results) - passed, "cases": results}
    destination = ROOT / "docs/evidence" / ("differential-full.json" if args.full else "differential-foundation.json")
    if args.report:
        destination = target
        with destination.open('x') as stream:
            json.dump(report, stream, ensure_ascii=False, indent=2)
            stream.write('\n')
    else:
        write_json(destination, report)
    print(f"{passed}/{len(results)} 通过；报告: {destination}")
    return 0 if passed == len(results) and report["unchanged_during_verification"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
