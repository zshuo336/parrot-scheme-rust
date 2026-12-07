#!/usr/bin/env python3
"""在指定远端核对宿主根复用零申请，以及登记表逐申请拒绝和恢复。"""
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
    parser.add_argument('--baseline', action='store_true')
    parser.add_argument('--persistent', action='store_true', help='从选定的宿主根登记表扩容开始持续拒绝全部申请')
    parser.add_argument('--no-default-features', action='store_true')
    parser.add_argument('--arm64', action='store_true')
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    before = source_digests()
    probe = ROOT / 'tools/RootAllocationProbe.rs'
    tools = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in [probe, Path(__file__)]}
    work = ROOT / '.env/root-allocation-review' / report.stem
    work.mkdir(parents=True, exist_ok=False)
    directory = work / 'target'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(directory))
    target_args, rust_args, runner = [], [], []
    elf, emulator_sha256 = None, None
    if args.arm64:
        target = 'aarch64-unknown-linux-musl'
        sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
        linker = sysroot / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
        environment.update({
            'CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER': str(linker),
            'CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS': '-C linker-flavor=ld.lld -C link-self-contained=yes',
        })
        target_args = ['--target', target]
        rust_args = target_args + ['-C', 'linker=' + str(linker), '-C', 'linker-flavor=ld.lld', '-C', 'link-self-contained=yes']
        directory /= target
        emulator = ROOT / '.env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static'
        emulator_sha256 = hashlib.sha256(emulator.read_bytes()).hexdigest()
        runner = [str(emulator), '-cpu', 'cortex-a72']
    steps, cases = [], []

    def execute(command):
        try:
            result = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True,
                                    text=True, timeout=600, preexec_fn=no_core)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error)}
        steps.append(step)
        return step

    build = execute(['cargo', 'build', '--release', '--offline', '--locked', '-p',
                     'parrot-scheme-rust', '--lib', *target_args,
                     *(['--no-default-features'] if args.no_default_features else [])])
    observation = None
    if build['exit_code'] == 0:
        library = directory / 'release'
        compiled = execute(['rustc', '--edition=2024', '-O', *rust_args,
                            '--crate-name', 'root_allocation_probe', str(probe),
                            '--extern', 'parrot_scheme_rust=' + str(library / 'libparrot_scheme_rust.rlib'),
                            '-L', 'dependency=' + str(library / 'deps'), '-o', str(work / 'probe')])
        if compiled['exit_code'] == 0:
            if args.arm64:
                header = (work / 'probe').read_bytes()[:20]
                elf = {'sha256': hashlib.sha256((work / 'probe').read_bytes()).hexdigest(),
                       'class': header[4], 'machine': int.from_bytes(header[18:20], 'little')}
                if header[:4] != b'\x7fELF' or elf['class'] != 2 or elf['machine'] != 183:
                    raise RuntimeError('不是ARM64 ELF')
            command = runner + [str(work / 'probe')]
            # Even the baseline must satisfy the final contract to count as passing.
            for scenario, index in [('reuse', 0), ('reuse', 2**64 - 1)]:
                step = execute(command + [scenario, str(index)])
                fields = step.get('stdout', '').strip().split('\t')
                valid = step['exit_code'] == 0 and fields == [scenario, str(index), '0', '0', 'true']
                cases.append({'scenario': scenario, 'rejected_index': index, 'passed': valid,
                              'exit_code': step['exit_code']})
            if not args.baseline:
                step = execute(command + ['growth', '0'])
                fields = step.get('stdout', '').strip().split('\t')
                if step['exit_code'] == 0 and len(fields) == 5 and fields[:2] == ['growth', '0'] and fields[3:] == ['0', 'true']:
                    observation = int(fields[2])
                if observation is not None and 0 < observation <= 64:
                    modes = ('growth', 'persistent') if args.persistent else ('growth',)
                    for scenario in modes:
                        for index in range(1, observation + 1):
                            step = execute(command + [scenario, str(index)])
                            fields = step.get('stdout', '').strip().split('\t')
                            valid = (step['exit_code'] == 0 and len(fields) == 5
                                     and fields[:2] == [scenario, str(index)] and fields[-1] == 'true'
                                     and (int(fields[3]) == int(fields[2])-index+1 and int(fields[3]) >= 2
                                          if scenario == 'persistent' else fields[3] == '1'))
                            cases.append({'scenario': scenario, 'rejected_index': index,
                                          'passed': valid, 'exit_code': step['exit_code']})
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == digest
        for path, digest in tools.items())
    success = (not args.baseline and observation is not None and 0 < observation <= 64
               and len(cases) == observation * (2 if args.persistent else 1) + 2
               and all(c['passed'] for c in cases) and unchanged)
    data = {'schema_version': 1, 'success': success, 'tests': len(cases),
            'passed': sum(c['passed'] for c in cases), 'cases': cases, 'steps': steps,
            'growth_allocations': observation, 'source_digests': before,
            'source_unchanged': unchanged, 'tool_digests': tools, 'execution': context(),
            'baseline': args.baseline, 'no_default_features': args.no_default_features,
            'arm64': args.arm64, 'elf': elf,
            'emulator_sha256': emulator_sha256,
            'scope': '预热根容量后256轮公开标量导入、pair_car/cdr、vector_ref和Root克隆释放必须零申请，持续拒绝全部申请仍成功；另逐点拒绝实际登记表扩容，要求Resource、已有根保活、GC及同VM求值42恢复。每次独立进程；不覆盖VM初始化、其他Arc、持续全域OOM或板测。'}
    if args.persistent:
        data['scope'] = '已预留槽位的根复用零分配。登记表扩容从每个标定点持续拒绝申请，要求空诊断 Resource、全部旧根保活、GC 和同 VM 恢复。'
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: data[k] for k in ['success', 'tests', 'passed', 'growth_allocations', 'source_unchanged']}), flush=True)
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
