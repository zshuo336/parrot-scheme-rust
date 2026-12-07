#!/usr/bin/env python3
"""远端测量公开VM只导入并释放句柄时的登记表驻留，不以RSS代替活跃申请。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--no-default-features', action='store_true')
    parser.add_argument('--arm64', action='store_true')
    parser.add_argument('--held-roots', type=int, default=0)
    parser.add_argument('--reject-bytes', type=int, default=0)
    args = parser.parse_args()
    if not 0 <= args.held_roots <= 65536 or args.reject_bytes < 0:
        parser.error('持有根数必须在0至65536之间，拒绝阈值不能为负数')
    if args.reject_bytes and not args.held_roots:
        parser.error('持续拒绝登记余量申请的专项必须同时保留存活根')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/root-retirement-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    environment = dict(os.environ, CARGO_TARGET_DIR=str(work / 'target'))
    target_name = 'aarch64-unknown-linux-musl' if args.arm64 else None
    target_arguments = ['--target', target_name] if target_name else []
    library_directory = work / 'target' / (target_name or '') / 'release'
    executable = work / 'probe'
    runner, linker_arguments, emulator_digest = [], [], None
    if args.arm64:
        emulator = ROOT / '.env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static'
        sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
        linker = sysroot / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
        if not emulator.is_file() or not linker.is_file():
            raise SystemExit('独立QEMU或Rust自带链接器缺失')
        runner = [str(emulator), '-cpu', 'cortex-a72']
        linker_arguments = ['-C', 'linker=' + str(linker), '-C', 'linker-flavor=ld.lld',
                            '-C', 'link-self-contained=yes']
        emulator_digest = hashlib.sha256(emulator.read_bytes()).hexdigest()
    probe = ROOT / 'tools/RootRetirementProbe.rs'
    before = source_digests()
    tools = {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
             for path in [probe, Path(__file__)]}
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust',
         '--lib', *target_arguments,
         *(['--no-default-features'] if args.no_default_features else [])],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'root_retirement', str(probe),
         *target_arguments, *linker_arguments,
         '--extern', 'parrot_scheme_rust=' + str(library_directory / 'libparrot_scheme_rust.rlib'),
         '-L', 'dependency=' + str(library_directory / 'deps'), '-o', str(executable)],
    ]
    steps, cases = [], []
    for command in commands:
        run = subprocess.run(command, cwd=ROOT, env=environment,
                             capture_output=True, text=True, timeout=600)
        steps.append({'command': command, 'exit_code': run.returncode,
                      'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    arm64_elf = None
    built = len(steps) == 2 and all(step['exit_code'] == 0 for step in steps)
    if built and args.arm64:
        with executable.open('rb') as binary:
            header = binary.read(64)
        arm64_elf = header[:6] == b'\x7fELF\x02\x01' and struct.unpack_from('<H', header, 18)[0] == 183
    if built and (not args.arm64 or arm64_elf):
        for iterations in [65536, 262144, 1048576]:
            command = [*runner, str(executable), str(iterations), str(args.held_roots), str(args.reject_bytes)]
            run = subprocess.run(command, cwd=ROOT, env=environment,
                                 capture_output=True, text=True, timeout=120)
            steps.append({'command': command, 'exit_code': run.returncode,
                          'stdout': run.stdout, 'stderr': run.stderr})
            fields = run.stdout.strip().split('\t')
            parsed = (len(fields) == 4 and fields[0] == str(iterations)
                      and fields[1].isdigit() and fields[2].isdigit())
            case = {'iterations': iterations, 'passed': parsed and run.returncode == 0
                    and fields[3] == 'true' and max(map(int, fields[1:3])) <= 32768}
            if parsed:
                case.update(retained_bytes=int(fields[1]), peak_growth_bytes=int(fields[2]))
            measurements = dict(field.split('=', 1) for field in run.stderr.strip().split('\t')
                                if '=' in field)
            for field in ['held', 'rejections', 'nanoseconds']:
                if measurements.get(field, '').isdigit():
                    case[field] = int(measurements[field])
            case['passed'] = (case['passed'] and case.get('held') == args.held_roots
                              and case.get('nanoseconds', 0) > 0
                              and (not args.reject_bytes or case.get('rejections', 0) > 0))
            cases.append(case)
            print(json.dumps(case), flush=True)
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == digest
        for name, digest in tools.items())
    report = {'schema_version': 1,
              'success': len(cases) == 3 and all(case['passed'] for case in cases) and unchanged,
              'tests': len(cases), 'passed': sum(case['passed'] for case in cases),
              'cases': cases, 'steps': steps, 'source_digests': before,
              'source_unchanged': unchanged, 'tool_sources': tools,
              'no_default_features': args.no_default_features, 'execution': context(),
              'held_roots': args.held_roots, 'reject_bytes': args.reject_bytes,
              'target': target_name or 'host', 'arm64_elf': arm64_elf,
              'emulator_sha256': emulator_digest,
              'scope': ('独立QEMU cortex-a72执行已核对ARM64 ELF的专项，不裁定完整ARM语言门禁或RK3576板测。'
                        if args.arm64 else '')
                       + '公开VM预热256次后分别65536/262144/1048576次布尔datum导入、克隆及释放；'
                       '测量窗口不求值、不GC，累计GC次数及受管对象数不变；核对旧克隆句柄与列表保活，'
                       '随后GC和同VM求值42恢复。系统分配器实际请求的活跃净增长及峰值增长须各不超过32768字节；'
                       f'额外保留{args.held_roots}个布尔Root，预热不少于持有数量四倍；'
                       f'预热及测量阶段持续拒绝单次不小于{args.reject_bytes}字节的申请（0表示关闭），'
                       '启用拒绝时必须实际发生失败且全部导入及保留句柄恢复成功。耗时仅记录，不裁定固定设备时延。'
                       '不是RSS、全部宿主对象图、任意持续OOM、全平台或真实设备容量证明。'}
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
