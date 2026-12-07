#!/usr/bin/env python3
"""公开VM端口真实4MiB增长申请的拒绝、内容原子性和同VM恢复。"""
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
        raise SystemExit('只允许指定远端')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--no-default-features', action='store_true')
    parser.add_argument('--persistent', action='store_true', help='再检查扩容失败后持续拒绝全部申请')
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    work = ROOT / '.env/port-growth' / report.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    probe = ROOT / 'tools/PortGrowthProbe.rs'
    sources = {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
               for path in [probe, Path(__file__)]}
    target = work / 'target'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(target))
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust',
         '--lib', *(['--no-default-features'] if args.no_default_features else [])],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'port_growth_probe', str(probe),
         '--extern', 'parrot_scheme_rust=' + str(target / 'release/libparrot_scheme_rust.rlib'),
         '-L', 'dependency=' + str(target / 'release/deps'), '-o', str(work / 'probe')],
        [str(work / 'probe'), 'observe'],
        [str(work / 'probe'), 'reject'],
    ]
    if args.persistent:
        commands.append([str(work / 'probe'), 'persistent'])
    steps, cases = [], []
    for index, command in enumerate(commands):
        result = subprocess.run(command, cwd=ROOT, env=environment, text=True,
                                capture_output=True, timeout=600)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if index >= 2:
            fields = result.stdout.strip().split('\t')
            passed = (result.returncode == 0 and len(fields) == 4 and fields[0] == 'growth'
                      and int(fields[1]) > 0 and (int(fields[2]) >= 2 if index == 4 else int(fields[2]) == index-2)
                      and fields[3] == 'true')
            cases.append({'name': command[-1], 'passed': passed, 'stdout': result.stdout})
        if result.returncode:
            break
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == digest
        for name, digest in sources.items())
    success = (len(steps) == len(commands) and all(step['exit_code'] == 0 for step in steps)
               and len(cases) == len(commands)-2 and all(case['passed'] for case in cases) and unchanged)
    data = {'schema_version': 1, 'success': success, 'tests': len(commands)-2, 'cases': cases,
            'configuration': 'no_std' if args.no_default_features else 'std',
            'steps': steps, 'source_digests': before, 'source_unchanged': unchanged,
            'tool_sources': sources, 'execution': context(),
            'scope': '两个独立进程先通过公开VM写入524288字符，再实际观察或拒绝首次4194304字节端口增长申请。拒绝要求恰好一次真实注入、Resource错误、旧524288字符完整且未追加、随后提取/GC/同VM求值42恢复；正常进程要求1048575字符。注入一次后允许诊断与清理申请，不代表持续全域OOM、其他clone、任意端口或设备allocator验收。no_std由std宿主驱动。'}
    if args.persistent:
        data['scope'] = '两次原有正常/单次拒绝场景，加一次 4 MiB 扩容起持续拒绝全部分配，验证诊断降级、数据原子性、同一 VM 恢复。'
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({'success': success, 'cases': cases}, ensure_ascii=False))
    if not success:
        for step in steps:
            print(step['stderr'][-4000:])
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
