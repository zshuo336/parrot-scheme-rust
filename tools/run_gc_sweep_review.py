#!/usr/bin/env python3
"""仅在远端测量大批失根槽的GC工作区，并在清扫窗口拒绝大分配。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def no_core():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('GC故障注入只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧报告')
    work = ROOT / '.env/gc-sweep-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    probe = ROOT / 'tools/GcSweepProbe.rs'
    tools = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in [probe, Path(__file__)]}
    environment = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / '.env/target-gc-sweep'))
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--lib'],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'gc_sweep_probe', str(probe),
         '--extern', f'parrot_scheme_rust={environment["CARGO_TARGET_DIR"]}/release/libparrot_scheme_rust.rlib',
         '-L', f'dependency={environment["CARGO_TARGET_DIR"]}/release/deps', '-o', str(work / 'probe')],
    ]
    steps, cases = [], []
    for command in commands:
        run = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True,
                             text=True, timeout=600)
        steps.append({'command': command, 'exit_code': run.returncode,
                      'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    if len(steps) == 2 and all(s['exit_code'] == 0 for s in steps):
        for objects in [4096, 8192, 16384]:
            for mode in ['observe', 'reject']:
                command = [str(work / 'probe'), str(objects), mode]
                try:
                    run = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True,
                                         text=True, timeout=60, preexec_fn=no_core)
                    step = {'command': command, 'exit_code': run.returncode,
                            'stdout': run.stdout, 'stderr': run.stderr}
                except subprocess.TimeoutExpired as error:
                    step = {'command': command, 'exit_code': 124, 'timed_out': True,
                            'stdout': str(error.stdout), 'stderr': str(error.stderr)}
                steps.append(step)
                case = {'objects': objects, 'mode': mode, 'passed': False}
                if step['exit_code'] == 0:
                    fields = list(map(int, step['stdout'].strip().split('\t')))
                    if len(fields) == 5:
                        case.update(max_allocation_bytes=fields[1], total_requested_bytes=fields[2],
                                    rejected_allocations=fields[3], remaining_objects=fields[4])
                        case['passed'] = fields[0] == objects and fields[1] < 65536 and fields[3] == 0
                cases.append(case)
                print(json.dumps(case, ensure_ascii=False), flush=True)
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == digest for name, digest in tools.items())
    report = {'schema_version': 1, 'success': len(cases) == 6 and all(c['passed'] for c in cases) and unchanged,
              'tests': len(cases), 'passed': sum(c['passed'] for c in cases), 'cases': cases,
              'steps': steps, 'source_digests': before, 'source_unchanged': unchanged,
              'tool_sources': tools, 'execution': context(),
              'scope': '独立进程用公开VM导入4096/8192/16384个宿主引用再撤销其Root；仅在显式GC窗口观察或拒绝所有>=65536字节分配，验证原宿主根/列表保活、失根槽回收及同VM求值和再导入。限定回归要求窗口最大请求<65536；与既有标记工作区界限一致，不证明整个GC无分配或持续任意OOM可恢复。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'source_unchanged']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
