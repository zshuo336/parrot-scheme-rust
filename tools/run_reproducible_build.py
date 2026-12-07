#!/usr/bin/env python3
"""在项目.env内两次独立clean构建并比较制品，不安装系统软件或发布产品。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--build-id', required=True)
    args = parser.parse_args()
    if not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9_-]*', args.build_id):
        parser.error('构建编号非法')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧报告')
    build_root = ROOT / '.env/reproducible' / args.build_id
    build_root.mkdir(parents=True, exist_ok=False)
    a, b = build_root / 'a', build_root / 'b'
    env = dict(os.environ)
    env.update(SOURCE_DATE_EPOCH='0', TZ='UTC', LC_ALL='C', CARGO_INCREMENTAL='0')
    # rustc优先使用最后匹配的规则，生成文件的具体目录必须放在源码根规则之后。
    remap = [f'--remap-path-prefix={ROOT}=/src/parrot-scheme-rust',
             f'--remap-path-prefix={a}=/build', f'--remap-path-prefix={b}=/build']
    env['RUSTFLAGS'] = ' '.join([env.get('RUSTFLAGS', ''), *remap]).strip()
    before = source_digests()
    steps = []
    for directory in [a, b]:
        command = ['cargo', 'build', '--offline', '--locked', '--release', '--workspace', '--target-dir', str(directory)]
        started = time.monotonic()
        try:
            run = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True, timeout=900)
            step = {'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                    'stderr': text(failure.stderr), 'timed_out': True}
        step['elapsed_seconds'] = time.monotonic() - started
        steps.append(step)
        print(f'clean构建{directory.name}: {step["exit_code"]}', flush=True)
        if step['exit_code']:
            break
    products = ['parrot-scheme-rust', 'libparrot_scheme_rust.rlib', 'libparrot_scheme_rust_cli.rlib']
    comparisons = []
    if len(steps) == 2 and all(step['exit_code'] == 0 for step in steps):
        for name in products:
            first, second = a / 'release' / name, b / 'release' / name
            hashes = [sha(path) if path.is_file() else None for path in [first, second]]
            comparisons.append({'artifact': name, 'sha256': hashes,
                                'bytes': first.stat().st_size if first.is_file() else None,
                                'passed': hashes[0] is not None and hashes[0] == hashes[1]})
        outside = build_root / 'external-working-directory'
        outside.mkdir()
        for directory in [a, b]:
            command = [str(directory / 'release/parrot-scheme-rust'), '-e', '(+ 40 2)']
            run = subprocess.run(command, cwd=outside, env=env, capture_output=True, text=True, timeout=20)
            steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
    success = (len(steps) == 4 and all(step['exit_code'] == 0 for step in steps)
               and all(case['passed'] for case in comparisons) and len(comparisons) == 3
               and all(step['stdout'] == '42\n' and not step['stderr'] for step in steps[2:])
               and before == source_digests())
    report = {'schema_version': 1, 'success': success, 'tests': 5, 'steps': steps,
              'comparisons': comparisons, 'source_unchanged': before == source_digests(),
              'source_digests': before, 'execution': context(),
              'build_environment': {name: env[name] for name in ['SOURCE_DATE_EPOCH', 'TZ', 'LC_ALL', 'CARGO_INCREMENTAL', 'RUSTFLAGS']},
              'scope': '检查指定远端同工具链下两个空target独立release构建的CLI及两个rlib逐字节摘要，并在仓库外启动两个CLI；实际通过情况见comparisons和steps，不代表跨工具链可重现、许可证验收、版本升级回滚或正式发布。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'artifacts': comparisons}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
