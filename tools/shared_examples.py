"""对照发行包中真实文件在两个 CLI 上的输出字节、错误流和退出状态。"""
import hashlib
import importlib.util
import json
import subprocess
import tempfile

from jvm_cli_artifacts import current_cli
from current_jvm import extract_current


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(root, kit, rust_binary, report, reference=None):
    receipt = root / 'docs/evidence' / (reference + '.json') if reference else None
    snapshot, receipt, jar, artifacts = current_cli(root, receipt)
    manifest = root / 'compat/shared-examples.json'
    spec = json.loads(manifest.read_bytes())
    examples = kit / 'examples'
    programs = spec['programs']
    packaged = {p.name for p in examples.iterdir() if p.suffix in {'.scm', '.ss'}}
    if packaged != programs.keys():
        raise ValueError(f'顶层示例与执行清单不符：{packaged ^ programs.keys()}')
    hashes = {name: digest(examples / name) for name in programs}
    for name, expected in spec['jvm_examples_sha256'].items():
        hashes[name] = digest(examples / name)
        if hashes[name] != expected or expected != snapshot['files'].get('examples/' + name):
            raise ValueError(f'示例与冻结的 JVM 原文不同：{name}')
    if any(digest(root / 'examples' / name) != value for name, value in hashes.items()):
        raise ValueError('解包示例与本次交付源码不符')
    report.update(files=hashes, manifest_sha256=digest(manifest), java_reference=receipt.stem, java_reference_sha256=digest(receipt),
                  revision=snapshot['base_commit'], archive_sha256=snapshot['archive_sha256'],
                  jar_sha256=digest(jar), cli_artifacts=artifacts, rust_binary_sha256=digest(rust_binary), cases=[])
    commands = {'java': ['java', '-Xmx512m', '-jar', str(jar)], 'rust': [str(rust_binary)]}
    for name, case in programs.items():
        args = ['--library', case['library']] if 'library' in case else []
        scenarios = [(name, args + [name], '', case['stdout'])]
        if 'repl_expression' in case:
            data = f":load {name}\n{case['repl_expression']}\n:quit\n"
            scenarios.append((name + ' (REPL)', ['--repl', '--no-prompt'], data, case['repl_stdout']))
        for title, options, stdin, expected in scenarios:
            row = {'name': title, 'args': options, 'stdin': stdin, 'expected': expected}
            for engine, command in commands.items():
                proc = subprocess.run(command + options, cwd=examples, input=stdin.encode(),
                                      capture_output=True, timeout=90)
                row[engine] = {'exit_code': proc.returncode, 'stdout': proc.stdout.decode(),
                               'stderr': proc.stderr.decode(),
                               'passed': proc.returncode == 0 and proc.stdout == expected.encode() and not proc.stderr}
            report['cases'].append(row)
    directories = ('small', 'medium', 'large')
    expected_files = {name.removeprefix('examples/'): value for name, value in snapshot['files'].items()
                      if name.startswith(tuple(f'examples/{d}/' for d in directories))}
    actual_files = {str(p.relative_to(examples)): digest(p) for d in directories
                    for p in (examples / d).rglob('*') if p.is_file()}
    if not expected_files or actual_files != expected_files:
        raise ValueError('包内分级示例与 JVM 快照逐文件摘要不符')
    hashes.update(actual_files)

    # 上游驱动负责构造输入、工作目录和预期；每个场景在两个独立 CLI 上执行。
    with tempfile.TemporaryDirectory(dir=root / '.env') as stage:
        tree, selected = extract_current(stage)
        if selected != snapshot:
            raise ValueError('示例验证期间 JVM 快照发生变化')
        harness = tree / 'examples/check.py'
        report['upstream_harness_sha256'] = digest(harness)
        loader = importlib.util.spec_from_file_location('upstream_examples', harness)
        driver = importlib.util.module_from_spec(loader)
        loader.loader.exec_module(driver)
        driver.EXAMPLES = examples
        driver.ROOT = kit

        def check(name, cwd, arguments, expected):
            args = list(map(str, arguments))
            row = dict(name=name, cwd=str(cwd), args=args, stdin='', expected=expected+'\n')
            for engine, command in commands.items():
                proc = subprocess.run(command + args, cwd=cwd, input=b'', capture_output=True, timeout=90)
                row[engine] = dict(exit_code=proc.returncode, stdout=proc.stdout.decode(), stderr=proc.stderr.decode(),
                                   passed=proc.returncode == 0 and proc.stdout == row['expected'].encode() and not proc.stderr)
            report['cases'].append(row)
        driver.check = check
        driver.main()
    if current_cli(root, receipt) != (snapshot, receipt, jar, artifacts) or digest(receipt) != report['java_reference_sha256']:
        raise ValueError('共享示例运行期间 JVM 来源或制品发生变化')
    if not all(case[k]['passed'] for case in report['cases'] for k in commands):
        raise ValueError('共享示例差分失败，详见逐项输出')
