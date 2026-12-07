#!/usr/bin/env python3
"""测量公开VM启动的分配请求，不能将64位主机测量当成MCU最低RAM。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--no-default-features', action='store_true')
    parser.add_argument('--base-only', action='store_true')
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    work = ROOT / '.env/startup-memory' / report.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    probe = ROOT / 'tools/StartupMemoryProbe.rs'
    tools = {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
             for path in [probe, Path(__file__)]}
    target = work / 'target'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(target))
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust',
         '--lib', *(['--no-default-features'] if args.no_default_features else [])],
        ['rustc', '--edition=2024', '-O',
         *([] if args.no_default_features else ['--cfg', 'scheme_std']),
         '--crate-name', 'startup_memory_probe', str(probe),
         '--extern', 'parrot_scheme_rust=' + str(target / 'release/libparrot_scheme_rust.rlib'),
         '-L', 'dependency=' + str(target / 'release/deps'), '-o', str(work / 'probe')],
        *[[str(work / 'probe'), *(['base'] if args.base_only else [])] for _ in range(3)],
    ]
    steps, samples = [], []
    keys = ['thread_initialization_live_bytes',
            'startup_live_bytes', 'startup_peak_bytes', 'startup_allocation_calls',
            'evaluated_live_bytes', 'evaluated_peak_bytes', 'evaluated_allocation_calls',
            'dropped_live_bytes']
    for command in commands:
        result = subprocess.run(command, cwd=ROOT, env=environment, text=True,
                                capture_output=True, timeout=600)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if result.returncode:
            break
        if command[0] == str(work / 'probe'):
            fields = result.stdout.strip().split('\t')
            if len(fields) == 9 and fields[0] == 'memory':
                samples.append(dict(zip(keys, map(int, fields[1:]))))
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == digest
        for name, digest in tools.items())
    success = (len(steps) == 5 and all(step['exit_code'] == 0 for step in steps)
               and len(samples) == 3 and all(sample['dropped_live_bytes'] == 0 for sample in samples)
               and unchanged)
    data = {'schema_version': 1, 'success': success, 'tests': 3,
            'configuration': 'no_std' if args.no_default_features else 'std',
            'library_profile': 'base' if args.base_only else 'full',
            'samples': samples, 'steps': steps, 'source_digests': before,
            'source_unchanged': unchanged, 'tool_sources': tools, 'execution': context(),
            'scope': '三个独立进程测量指定library_profile的公开VM初始化、求值42后GC、销毁；base配置由LibrarySet::only创建，full沿用默认VM。std先显式初始化公开ThreadInterrupt的线程局部状态，单列其常驻请求；VM销毁后相对该线程基线要求归零，不将线程生命周期误当成VM生命周期。记录allocator请求活跃字节、峰值和次数，不设硬件合格阈值，不包括分配器内部元数据、realloc隐藏工作区、栈、代码映像或RSS，不推导32位MCU最低RAM、全域OOM恢复或裸机可启动。no_std由std测量宿主驱动。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({key: data[key] for key in ['success', 'configuration', 'samples']},
                     ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
