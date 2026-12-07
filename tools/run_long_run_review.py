#!/usr/bin/env python3
"""仅在指定远端测量同一VM的编译替换、保活、失败恢复及驻留趋势。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import threading
import time

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
ARM = 'aarch64-unknown-linux-musl'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('持续运行测试只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--rounds', type=int, default=4096)
    parser.add_argument('--seconds', type=int, default=300)
    parser.add_argument('--target', choices=['host', ARM], default='host')
    parser.add_argument('--workload', choices=['synchronous', 'asynchronous'], default='synchronous')
    args = parser.parse_args()
    if not 256 <= args.rounds <= 1000000 or not 0 <= args.seconds <= 3600:
        parser.error('rounds需为256..1000000，seconds需为0..3600')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖历史报告')
    work = ROOT / '.env/long-run-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    asynchronous = args.workload == 'asynchronous'
    probe = ROOT / 'tools' / ('AsyncLongRunProbe.rs' if asynchronous else 'LongRunProbe.rs')
    tool_sources = {str(p.relative_to(ROOT)): digest(p)
                    for p in [probe, Path(__file__)]}
    environment = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / '.env/target-long-run'))
    cargo_flags, rustc_flags, runner = [], [], []
    release = Path(environment['CARGO_TARGET_DIR']) / 'release'
    executable = work / 'probe'
    binary_sha256 = None
    if args.target == ARM:
        emulator = ROOT / '.env/qemu/8.2.2-ubuntu1.18/usr/bin/qemu-aarch64-static'
        sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
        linker = sysroot / 'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
        for path in (emulator, linker):
            tool_sources[str(path.relative_to(ROOT))] = digest(path)
        target_dir = ROOT / '.env/target-arm-emulation'
        release = target_dir / ARM / 'release'
        environment.update(CARGO_TARGET_DIR=str(target_dir),
                           CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=str(linker),
                           CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS=
                           '-C linker-flavor=ld.lld -C link-self-contained=yes')
        cargo_flags = ['--target', ARM]
        rustc_flags = [*cargo_flags, '-C', f'linker={linker}', '-C', 'linker-flavor=ld.lld',
                       '-C', 'link-self-contained=yes']
        runner = [str(emulator), '-cpu', 'cortex-a72']
    commands = [
        ['cargo', 'build', '--release', '--offline', '--locked', '-p', 'parrot-scheme-rust',
         '--lib', *cargo_flags],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'scheme_long_run', str(probe), *rustc_flags,
         '--extern', f'parrot_scheme_rust={release}/libparrot_scheme_rust.rlib',
         '-L', f'dependency={release}/deps', '-o', str(executable)],
        [*runner, str(executable), str(args.rounds), str(args.seconds)],
    ]
    steps = []
    for index, command in enumerate(commands):
        if index == 2:
            binary_sha256 = digest(executable)
            if args.target == ARM:
                with executable.open('rb') as stream:
                    header = stream.read(64)
                if header[:6] != b'\x7fELF\x02\x01' or int.from_bytes(header[18:20], 'little') != 183:
                    steps.append({'command': command, 'exit_code': 1, 'stdout': '',
                                  'stderr': '探针 ELF 架构与 AArch64 目标不符'})
                    break
        started = time.monotonic()
        process = subprocess.Popen(command, cwd=ROOT, env=environment, text=True,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
        streams = {'stdout': [], 'stderr': []}
        last_progress = 0.0

        def consume(name, stream):
            nonlocal last_progress
            for line in stream:
                streams[name].append(line)
                if index == 2 and name == 'stdout':
                    fields = line.rstrip().split('\t')
                    elapsed = time.monotonic() - started
                    if fields[0] == 'sample' and elapsed - last_progress >= 30:
                        last_progress = elapsed
                        print(f'持续运行: {fields[1]}轮，{int(fields[2]) / 1000:.1f}秒，'
                              f'存活对象{fields[3]}，代码槽{fields[5]}，RSS {fields[9]}字节', flush=True)

        readers = [threading.Thread(target=consume, args=(name, pipe), daemon=True)
                   for name, pipe in [('stdout', process.stdout), ('stderr', process.stderr)]]
        for reader in readers:
            reader.start()
        timed_out = False
        try:
            exit_code = process.wait(timeout=max(600, args.seconds + 600) if index == 2 else 600)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
            exit_code, timed_out = 124, True
        for reader in readers:
            reader.join()
        step = {'command': command, 'exit_code': exit_code, 'timed_out': timed_out,
                'elapsed_seconds': time.monotonic() - started,
                **{name: ''.join(lines) for name, lines in streams.items()}}
        steps.append(step)
        if exit_code:
            print(step['stderr'][-4000:], flush=True)
            break
    samples, completed = [], None
    if len(steps) == 3:
        for line in steps[-1]['stdout'].splitlines():
            fields = line.split('\t')
            if fields[0] == 'sample' and len(fields) == 10:
                samples.append(dict(zip(['round', 'elapsed_ms', 'heap_objects', 'heap_bytes',
                                         'code_slots', 'code_functions', 'code_instructions',
                                         'collections', 'resident_bytes'], map(int, fields[1:]))))
            elif fields[0] == 'complete' and len(fields) == 3:
                completed = {'rounds': int(fields[1]), 'elapsed_ms': int(fields[2])}
    unchanged = before == source_digests() and all(
        digest(ROOT / name) == expected for name, expected in tool_sources.items())
    success = (len(steps) == 3 and all(s['exit_code'] == 0 for s in steps)
               and completed is not None and completed['rounds'] >= args.rounds
               and completed['elapsed_ms'] >= args.seconds * 1000
               and len(samples) >= 2 and unchanged and digest(executable) == binary_sha256)
    report = {'schema_version': 1, 'success': success,
              'tests': 6 if asynchronous else 7, 'workload': args.workload,
              'completed': completed, 'samples': samples, 'steps': steps,
              'target': args.target, 'probe_sha256': binary_sha256,
              'rss_source': 'QEMU 用户态进程' if runner else 'Linux 原生进程',
              'source_digests': before, 'source_unchanged': unchanged,
              'tool_sources': tool_sources, 'execution': context(),
              'requested_rounds': args.rounds, 'requested_seconds': args.seconds,
              'scope': ('同一公开VM及固定回调线程持续运行：跨线程成功、跨线程失败、手动时钟到期、取消、'
                       '保留十六个退役token后的迟到完成拒绝、清理次数/线程身份及同VM恢复六类观察。'
                       '每轮四次异步操作，每128轮主动GC，使用与同步探针相同的受管对象/代码增长界限；'
                       'Linux RSS仅记录，不裁定任意程序无泄漏。手动时钟不验证实际定时器精度，'
                       '不覆盖全部竞态、异步I/O、全域OOM、全天候驻留、设备或硬实时。'
                       if asynchronous else
                       '同一公开VM持续运行：固定形状编译替换、卫生宏、环对象退役、旧闭包及其子闭包、'
                       '多次续延恢复、类型错误来源与同VM恢复七类观察。每128轮主动GC，断言预热后受管对象和'
                       '代码保留在明确界限内，记录Linux RSS但不把RSS波动判为泄漏。没有覆盖异步宿主、'
                       '所有对象图、全域OOM、实际设备、全天候驻留或硬实时；通过仅限本候选本时长。')}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'completed', 'source_unchanged']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
