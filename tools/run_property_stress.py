#!/usr/bin/env python3
"""在远端以固定随机种子扩展属性回归，记录失败语料和不可变候选。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import threading
import time

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def corpus_files():
    return sorted(path for path in ROOT.joinpath('crates').rglob('*') if path.is_file()
                  and (path.suffix == '.proptest-regressions' or 'proptest-regressions' in path.parts))


def candidate_sources():
    corpus = {str(path.relative_to(ROOT)) for path in corpus_files()}
    return {name: value for name, value in source_digests().items() if name not in corpus}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('属性压力测试只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--cases', type=int, default=4096)
    parser.add_argument('--seed', type=int, default=20261121)
    parser.add_argument('--reader-only', action='store_true', help='在 release 配置单独运行随机 Unicode Reader 属性')
    args = parser.parse_args()
    if not 256 <= args.cases <= 1_000_000 or not 0 <= args.seed < 1 << 64:
        parser.error('cases需为256..1000000，seed需为u64')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖属性测试历史')
    reader_property = 'reader_rejects_or_accepts_without_panicking'
    command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--test', 'properties']
    if args.reader_only:
        command.extend(['--release', reader_property, '--', '--exact'])
    else:
        command.append('--')
    command.extend(['--test-threads=2', '--format=pretty'])
    planned = 1 if args.reader_only else 6
    environment = dict(os.environ, PROPTEST_CASES=str(args.cases), PROPTEST_RNG_SEED=str(args.seed))
    sources = candidate_sources()
    corpus_before = {str(path.relative_to(ROOT)): path.read_text() for path in corpus_files()}
    harness_sha = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    timed_out = False
    process = subprocess.Popen(command, cwd=ROOT, env=environment, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, text=True, start_new_session=True)
    started = time.monotonic()
    streams = {'stdout': [], 'stderr': []}
    completed = []

    def read_stream(name, pipe):
        for line in pipe:
            streams[name].append(line)
            match = re.fullmatch(r'test (\S+) \.\.\. (ok|FAILED)\n', line)
            if name == 'stdout' and match:
                elapsed = time.monotonic() - started
                completed.append({'name': match[1], 'passed': match[2] == 'ok',
                                  'elapsed_seconds': elapsed})
                print(f'属性进度 {len(completed)}/{planned}: {match[1]} {match[2]}，'
                      f'每项{args.cases}样本，累计{elapsed:.1f}秒', flush=True)

    readers = [threading.Thread(target=read_stream, args=(name, pipe), daemon=True)
               for name, pipe in [('stdout', process.stdout), ('stderr', process.stderr)]]
    for reader in readers:
        reader.start()
    try:
        exit_code = process.wait(timeout=1800)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        exit_code = 124
        timed_out = True
    for reader in readers:
        reader.join()
    stdout, stderr = [''.join(streams[name]) for name in ['stdout', 'stderr']]
    summary = re.search(r'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;.*?(\d+) filtered out;', stdout)
    passed, failed, ignored, filtered = map(int, summary.groups()) if summary else (0, 0, 0, 0)
    corpus = {str(path.relative_to(ROOT)): path.read_text() for path in corpus_files()}
    unchanged = sources == candidate_sources() and harness_sha == hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    selection = ([case['name'] for case in completed] == [reader_property] if args.reader_only
                 else filtered == 0 and len({case['name'] for case in completed}) == planned)
    scope = ('Reader 随机 Unicode 输入专项，按指定样本数检查有界读取在合法值或错误处返回。'
             if args.reader_only else '6 个属性的固定种子扩大样本回归，含递归 datum 往返及显式预算下混合语法编译执行。')
    report = {'schema_version': 1, 'success': exit_code == 0 and passed == planned and selection
              and failed == ignored == 0 and unchanged,
              'tests': passed + failed, 'passed': passed, 'failed': failed, 'ignored': ignored,
              'filtered': filtered, 'cases_per_property': args.cases, 'seed': args.seed,
              'source_digests': sources, 'source_unchanged': unchanged, 'harness_sha256': harness_sha,
              'execution': context(), 'command': command, 'exit_code': exit_code, 'timed_out': timed_out,
              'elapsed_seconds': time.monotonic() - started, 'completed_properties': completed,
              'regression_corpus_before': corpus_before, 'regression_corpus': corpus,
              'stdout': stdout, 'stderr': stderr,
              'scope': scope}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'cases_per_property', 'seed', 'source_unchanged']}))
    if not report['success']:
        print(stdout[-8000:] + stderr[-8000:])
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
