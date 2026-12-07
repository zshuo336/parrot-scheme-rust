#!/usr/bin/env python3
"""跨线程释放最后宿主根，同时执行GC及槽复用，核对只在VM线程析构一次。"""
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
    parser.add_argument('--arm64', action='store_true')
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    work = ROOT / '.env/root-concurrency-review' / report.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    probe = ROOT / 'tools/RootConcurrencyProbe.rs'
    tools = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in [probe, Path(__file__)]}
    target = work / 'target'
    environment = dict(os.environ, CARGO_TARGET_DIR=str(target))
    target_args, linker_args, runner, emulator_sha256 = [], [], [], None
    if args.arm64:
        platform = 'aarch64-unknown-linux-musl'
        sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
        linker = sysroot / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
        environment.update({
            'CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER': str(linker),
            'CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS': '-C linker-flavor=ld.lld -C link-self-contained=yes',
        })
        target_args = ['--target', platform]
        linker_args = ['-C', 'linker=' + str(linker), '-C', 'linker-flavor=ld.lld', '-C', 'link-self-contained=yes']
        target /= platform
        emulator = ROOT / '.env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static'
        emulator_sha256 = hashlib.sha256(emulator.read_bytes()).hexdigest()
        runner = [str(emulator), '-cpu', 'cortex-a72']
    library = target / 'release'
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--lib',
         *target_args, *(['--no-default-features'] if args.no_default_features else [])],
        ['rustc', '--edition=2024', '-O', *target_args, *linker_args,
         '--crate-name', 'root_concurrency_probe', str(probe),
         '--extern', 'parrot_scheme_rust=' + str(library / 'libparrot_scheme_rust.rlib'),
         '-L', 'dependency=' + str(library / 'deps'), '-o', str(work / 'probe')],
        [*runner, str(work / 'probe')],
    ]
    steps, elf = [], None
    for index, command in enumerate(commands):
        result = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=600)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if result.returncode:
            break
        if index == 1 and args.arm64:
            header = (work / 'probe').read_bytes()[:20]
            elf = {'sha256': hashlib.sha256((work / 'probe').read_bytes()).hexdigest(),
                   'class': header[4], 'machine': int.from_bytes(header[18:20], 'little')}
            if header[:4] != b'\x7fELF' or elf['class'] != 2 or elf['machine'] != 183:
                raise ValueError('不是ARM64 ELF')
    unchanged = before == source_digests() and all(
        hashlib.sha256((ROOT / p).read_bytes()).hexdigest() == digest for p, digest in tools.items())
    success = (len(steps) == 3 and all(s['exit_code'] == 0 for s in steps)
               and steps[-1]['stdout'].strip() == '32\t32\ttrue' and unchanged)
    data = {'schema_version': 1, 'success': success, 'tests': 32, 'passed': 32 if success else 0,
            'steps': steps, 'source_digests': before, 'source_unchanged': unchanged,
            'tool_digests': tools, 'execution': context(), 'arm64': args.arm64, 'elf': elf,
            'emulator_sha256': emulator_sha256, 'no_default_features': args.no_default_features,
            'scope': '32轮公开VM生命周期，每轮两个线程各2048次Root克隆/比较/释放，VM线程在最后根释放前后各32次GC与槽复用；宿主载荷未提前析构、最终在VM线程恰好析构一次，随后同VM求值42。另核对Root在VM释放后的克隆/比较/释放。不覆盖全部线程交错、ISR、目标最坏时延或板测。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: data[k] for k in ['success', 'tests', 'passed', 'source_unchanged']}), flush=True)
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
