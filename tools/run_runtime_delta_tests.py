"""在远端验证上游新增的 Rust 迁移、公共语料与两个发布示例。"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

from compat import parse_probe
from evidence_context import context
from jvm_reference_patch import ROOT, frozen_unchanged
from run_update_regression import source_digests


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('仅允许在指定远端运行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--batch', required=True)
    parser.add_argument('--junit', required=True, type=Path)
    parser.add_argument('--overlay', type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r'[a-z0-9-]+', args.batch):
        raise ValueError('非法批次名称')
    junit_path = args.junit.resolve()
    junit_path.relative_to(ROOT / 'docs/evidence')
    junit = json.loads(junit_path.read_text())
    reader_update = junit['java_reference_patch'].get('reader_delta')
    expected_tests = 1307 if reader_update else 1306
    if not junit['success'] or junit['totals'] != dict(tests=expected_tests, failures=0, errors=0, skipped=0):
        raise ValueError('完整 JVM 增量基线尚未通过')
    work = ROOT / '.env' / args.batch
    work.mkdir(exist_ok=False)
    source = ROOT
    before = source_digests()
    if args.overlay:
        source = work / 'rust'
        shutil.copytree(ROOT / 'crates', source / 'crates')
        shutil.copytree(ROOT / 'third_party', source / 'third_party')
        shutil.copytree(ROOT / 'patches/numeric', source / 'patches/numeric')
        (source / '.cargo').mkdir()
        shutil.copy2(ROOT / '.cargo/scheme-dependencies.toml', source / '.cargo')
        for name in ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rustfmt.toml']:
            shutil.copy2(ROOT / name, source / name)
        fiber = 'crates/scheme/tests/support/java_fiber.rs'
        if before[fiber] != '9087f09f104eeba7ba97ebb4ad8061743d1d9bc454349664a415d0f71db8ce9e':
            raise ValueError('现有 Fiber 测试已变化')
        for name in [fiber, 'crates/scheme/tests/continuation_stack_isolation.rs']:
            shutil.copy2(args.overlay / name, source / name)
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / '.env/target-runtime-upstream-audit'))
    rows, steps = [], []
    java_root = Path(junit['java_reference_patch']['source_root'])
    jar = java_root.parent / 'scheme-cli.jar'

    def command(name, argv, timeout=900):
        result = subprocess.run(argv, capture_output=True, text=True, env=env, cwd=source, timeout=timeout)
        steps.append(dict(name=name, command=list(map(str, argv)), exit_code=result.returncode,
                          stdout=result.stdout, stderr=result.stderr))
        if result.returncode:
            raise RuntimeError(name + ': ' + (result.stderr + result.stdout)[-1600:])
        return result.stdout

    def rust_digests():
        return source_digests(source)

    tested = rust_digests()
    error = None
    try:
        suites = [
            ('续延 std', 'continuation_stack_isolation', [], [], 6),
            ('续延 no_std', 'continuation_stack_isolation', ['--no-default-features'], [], 6),
            ('异步立即完成', 'java_runtime', [], ['java_fiber::repeated_immediate_completions_keep_one_shot_results_and_retirement'], 1),
        ]
        if reader_update:
            suites.extend([
                ('Reader std', 'reader_vector_dot', [], [], 3),
                ('Reader no_std', 'reader_vector_dot', ['--no-default-features'], [], 3),
            ])
        for name, target, flags, pattern, expected in suites:
            stdout = command(name, ['cargo', 'test', '--locked', '--offline', '-p', 'parrot-scheme-rust',
                                    *flags, '--test', target, *pattern, '--', '--test-threads=1',
                                    *(['--exact'] if pattern else [])])
            if not re.search(r'test result: ok\. ' + str(expected) + r' passed; 0 failed; 0 ignored;', stdout):
                raise ValueError(name + ' 实际执行数量不符')
            print(name, expected, flush=True)
        command('Rust 探针', ['cargo', 'build', '--locked', '--offline', '--bin', 'scheme-probe'])
        command('JVM 探针', ['javac', '-cp', jar, '-d', work, ROOT / 'tools/JavaProbe.java'])
        programs = []
        for corpus in ['assert-contract.json', 'continuation-stack.json']:
            for case in json.loads((java_root / 'testkit/r6rs' / corpus).read_text())['cases']:
                programs.append((case['id'], case['program'], case['stdout'], [], None))
        examples = {'tail-sum-display.ss': ('Hello World\n5000050000\n', [], 0),
                    'closure-and-values.ss': ('', ['(41 42)'], None)}
        if {p.name for p in (ROOT / 'examples').glob('*.ss')} != set(examples):
            raise ValueError('共享示例范围变化')
        for name, (output, values, status) in examples.items():
            programs.append((name, (ROOT / 'examples' / name).read_text(), output, values, status))
        for name, program, output, values, status in programs:
            path = work / (name + '.ss')
            path.write_text(program)
            expected = dict(output=output, values=values, exit_status=status, error=None)
            observed = {engine: parse_probe(command(engine + ' ' + name, [*argv, path]))
                        for engine, argv in [('jvm', ['java', '-cp', str(work) + ':' + str(jar), 'JavaProbe']),
                                             ('rust', [Path(env['CARGO_TARGET_DIR']) / 'debug/scheme-probe'])]}
            rows.append(dict(name=name, program=program, expected=expected, observed=observed,
                             passed=all(v == expected for v in observed.values())))
            print(name, rows[-1]['passed'], flush=True)
    except (ValueError, OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        error = str(exc)
        print(error, flush=True)
    unchanged = before == source_digests() and tested == rust_digests() and frozen_unchanged()
    executed = sum(len(re.findall(r'^test [^\n]+ \.\.\. (?:ok|FAILED)$', s['stdout'], re.M))
                   for s in steps if s['command'][0:2] == ['cargo', 'test'])
    report = dict(success=not error and bool(rows) and all(x['passed'] for x in rows) and unchanged,
                  tests=executed + len(rows), steps=steps, cases=rows, error=error,
                  parent_source_digests=before, source_digests=tested, source_unchanged=unchanged,
                  isolated_candidate=bool(args.overlay), junit_report_sha256=digest(junit_path),
                  java_jar_sha256=digest(jar), execution=context(),
                  scope=('JVM 增量测试方法的 Rust 迁移、两套上游语料与两个共享示例。'
                         + ('含 11 月 27 日 Reader 方法的双配置测试。' if reader_update else '')))
    with (ROOT / 'docs/evidence' / (args.batch + '.json')).open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
