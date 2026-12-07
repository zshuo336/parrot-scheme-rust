#!/usr/bin/env python3
"""在远端逐点拒绝显式或自动 GC 的申请，并检查同一 VM 的恢复。"""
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
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--legacy', action='store_true')
    parser.add_argument('--compatibility', action='store_true')
    parser.add_argument('--automatic', action='store_true')
    parser.add_argument('--persistent', action='store_true', help='从选中位置开始持续拒绝分配，直到公开调用返回')
    parser.add_argument('--no-default-features', action='store_true')
    args = parser.parse_args()
    if args.legacy and args.compatibility:
        parser.error('旧基线和兼容入口不能同时选择')
    if args.persistent and (args.legacy or args.compatibility):
        parser.error('持续拒绝使用当前可返回错误的接口')
    if args.automatic and (args.legacy or args.compatibility):
        parser.error('自动回收使用当前运行时的 run_slice 入口')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        parser.error('拒绝覆盖报告')
    work = ROOT / '.env/gc-failure-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    paths = [Path(__file__), ROOT / 'tools/GcFailureProbe.rs']
    tool_sources = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
    profile = 'nostd' if args.no_default_features else 'std'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / f'.env/target-gc-failure-{profile}'))
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--lib',
         *(['--no-default-features'] if args.no_default_features else [])],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'gc_failure_probe', str(paths[1]),
         *([] if args.legacy else ['--cfg', 'gc_fallible']),
         *(['--cfg', 'gc_compatibility'] if args.compatibility else []),
         '--extern', f'parrot_scheme_rust={environment["CARGO_TARGET_DIR"]}/release/libparrot_scheme_rust.rlib',
         '-L', f'dependency={environment["CARGO_TARGET_DIR"]}/release/deps', '-o', str(work / 'probe')],
    ]
    steps, cases = [], []

    def execute(command):
        try:
            run = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True,
                                 text=True, timeout=600, preexec_fn=no_core)
            step = {'command': command, 'exit_code': run.returncode,
                    'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error)}
        steps.append(step)
        return step

    for command in commands:
        if execute(command)['exit_code']:
            break
    allocations = 0
    if len(steps) == 2 and all(s['exit_code'] == 0 for s in steps):
        mode = ['automatic' if args.automatic else 'explicit']
        policy = ['--persistent'] if args.persistent else []
        probe = str(work / 'probe')
        # Identical active frames and heap give the allocation count of GC alone.
        # The first successful automatic slice can allocate again in its opcode.
        observation = execute([probe, '0', *(['calibrate'] if args.automatic else [])])
        if observation['exit_code'] == 0:
            fields = observation['stdout'].strip().split('\t')
            if len(fields) == 4 and fields[0] == '0' and fields[2:] == ['0', 'true']:
                allocations = int(fields[1])
        if args.automatic and allocations:
            control = execute([probe, '0', *mode])
            fields = control['stdout'].strip().split('\t') if not control['exit_code'] else []
            if len(fields) != 4 or fields[0] != '0' or fields[2:] != ['0', 'true'] or int(fields[1]) < allocations:
                allocations = 0
        if allocations > 512:
            raise RuntimeError('申请数超过逐点验收预算，须独立审查')
        for index in range(1, allocations + 1):
            step = execute([probe, str(index), *mode, *policy])
            fields = step.get('stdout', '').strip().split('\t')
            valid = step['exit_code'] == 0 and fields == [str(index), str(index), '1', 'true']
            if args.persistent:
                valid = (step['exit_code'] == 0 and len(fields) == 4 and fields[0] == str(index)
                         and fields[3] == 'true' and fields[1].isdigit() and fields[2].isdigit()
                         and int(fields[2]) == int(fields[1]) - index + 1 and int(fields[2]) >= 2)
            cases.append({'allocation_index': index, 'passed': valid, 'exit_code': step['exit_code']})
        print(json.dumps({'observed_allocations': allocations, 'passed': sum(c['passed'] for c in cases)}, ensure_ascii=False), flush=True)
    unchanged = before == source_digests() and all(hashlib.sha256((ROOT / p).read_bytes()).hexdigest() == h for p, h in tool_sources.items())
    report = {'schema_version': 1, 'success': allocations > 0 and len(cases) == allocations and all(c['passed'] for c in cases) and unchanged,
              'tests': len(cases), 'passed': sum(c['passed'] for c in cases),
              'observed_allocations': allocations, 'cases': cases, 'steps': steps,
              'source_digests': before, 'tool_sources': tool_sources, 'source_unchanged': unchanged,
              'execution': context(), 'legacy': args.legacy, 'compatibility': args.compatibility,
              'automatic': args.automatic, 'persistent': args.persistent,
              'no_default_features': args.no_default_features,
              'scope': '先观察公开显式GC窗口的申请数，再在相同夹具的独立进程逐点拒绝一次；要求fallible入口返回Resource（compatibility模式为原无返回值入口安全跳过清扫）、账本不变、重试GC后列表/共享向量/环/闭包/continuation/宿主引用保活及同VM求值42。单次拒绝后允许错误构造和清理，不证明持续全域OOM、全部图形、设备allocator或自动GC错误路径。'}
    if args.automatic:
        report['scope'] = '在已启动的同一程序及堆状态标定显式回收的申请数。分别经 run_slice 自然触发自动回收，每个独立进程拒绝其中一次申请并断言 GC 来源 Resource、终止提交、保留闭包、续延、共享环、宿主引用和根，随后同 VM 恢复。范围为所测对象图和单次拒绝。'
    if args.persistent:
        report['scope'] = ('自动' if args.automatic else '显式') + ' GC 在每个已标定申请点开始持续拒绝分配。要求返回 Resource 并安全降级诊断，释放故障后原 VM 的闭包、环、宿主引用及续延均可使用。仅覆盖本夹具 GC 窗口。'
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'source_unchanged']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
