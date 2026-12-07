"""在指定远端对数值原语 CALL 的每个实际分配点分别注入单次和持续拒绝。"""
import argparse
import hashlib
import json
from pathlib import Path
import resource
import subprocess
import sys

ROOT = Path.home() / 'parrot/lang/scheme'
sys.path.insert(0, str(ROOT / 'tools'))
from evidence_context import context
from run_update_regression import source_digests

PROBE = Path(__file__).with_name('NumericCallAllocationProbe.rs').resolve()
CASES = [
    ('odd?', 'p', '#t'), ('even?', 'ne', '#t'), ('even?', 'maximum', '#t'),
    ('odd?', 'last', '#t'), ('numerator', 'q', 'p'), ('denominator', 'q', 'd'),
    ('numerator', 'tiny', '1.0'), ('denominator', 'tiny', '+inf.0'),
    ('numerator', 'fraction', '-5.0'), ('denominator', 'fraction', '4.0'),
    ('positive?', 'maximum', '#t'), ('negative?', 'last', '#t'),
    ('negative?', 'fraction', '#t'), ('positive?', 'tiny', '#t'),
    ('zero?', 'tiny', '#f'), ('zero?', 'q', '#f'),
    ('positive?', 'q', '#t'), ('negative?', 'ne', '#t'),
    ('floor', 'q', '0'), ('ceiling', 'q', '1'), ('truncate', 'q', '0'),
    ('round', 'q', '1'), ('round', 'wide-tie', 'upper'), ('round', 'wide-neg', 'neg-upper'),
    ('floor', 'neg-below', 'neg-next'), ('ceiling', 'below', 'next'),
    ('truncate', 'neg-below', 'neg-mag'), ('round', 'below', 'next'), ('round', 'deep', 'high'),
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(command, profile, directory):
    args = ['cargo', 'build', '--offline', '--locked', '--lib', '-p', 'parrot-scheme-rust',
            '--message-format=json']
    if profile == 'no_std':
        args.append('--no-default-features')
    output = subprocess.check_output(command + args, text=True)
    rows = [json.loads(line) for line in output.splitlines()]
    library, = [Path(f) for row in rows if row.get('reason') == 'compiler-artifact'
                and row['target']['name'] == 'parrot_scheme_rust'
                for f in row['filenames'] if f.endswith('.rlib')]
    binary = directory / profile
    subprocess.run(command + ['rustc', '--edition=2024', '-Dwarnings', str(PROBE), '--extern',
                              'parrot_scheme_rust=' + str(library), '-L',
                              'dependency=' + str(library.parent / 'deps'), '-o', str(binary)],
                   check=True)
    return binary, library


def run_case(binary, case, ordinal, mode):
    result = subprocess.run([str(binary), *case, str(ordinal), mode], capture_output=True,
                            text=True, timeout=60)
    row = dict(case=case, ordinal=ordinal, mode=mode, exit_code=result.returncode,
               stdout=result.stdout, stderr=result.stderr)
    if result.returncode == 0:
        row['calls'], row['refusals'], row['slices'] = map(int, result.stdout.split())
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--batch', required=True, help='新证据批次')
    parser.add_argument('--candidate', help='远端隔离的 Cargo 候选目录名')
    args = parser.parse_args()
    if Path.cwd() != ROOT or any(not s or s in {'.', '..'} or Path(s).name != s
                                 for s in [args.batch, *([args.candidate] if args.candidate else [])]):
        parser.error('请从指定远端项目根目录执行，并提供单个目录名')
    command = ['bash', 'tools/env-run.sh']
    workspace = ROOT
    if args.candidate:
        command.extend(['--candidate', args.candidate])
        workspace = ROOT / '.env' / args.candidate
    evidence = ROOT / 'docs/evidence' / (args.batch + '.json')
    if evidence.exists():
        parser.error('批次已存在')
    directory = ROOT / '.runtime' / args.batch
    directory.mkdir()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    before = source_digests(workspace)
    report = dict(success=False, tests=0, source_digests=before, probe_sha256=digest(PROBE),
                  driver_sha256=digest(Path(__file__)), profiles={}, execution=context(),
                  scope='逐分配测试整数奇偶、分数分量、符号谓词和精确取整的所有 CALL 分片及同 VM 重试。')
    try:
        for profile in ('std', 'no_std'):
            binary, library = build(command, profile, directory)
            rows = []
            details = dict(cases=rows, binary_sha256=digest(binary), library_sha256=digest(library))
            report['profiles'][profile] = details
            for case in CASES:
                calibration = run_case(binary, case, 0, 'measure')
                rows.append(calibration)
                if calibration['exit_code'] != 0:
                    continue
                for ordinal in range(1, calibration['calls'] + 1):
                    for mode in ('once', 'persistent'):
                        rows.append(run_case(binary, case, ordinal, mode))
            details['failed'] = sum(row['exit_code'] != 0 for row in rows)
            report['tests'] += len(rows)
        report['source_unchanged'] = before == source_digests(workspace)
        report['success'] = report['source_unchanged'] and all(
            detail['failed'] == 0 for detail in report['profiles'].values())
    finally:
        with evidence.open('x') as stream:
            json.dump(report, stream, ensure_ascii=False, indent=2)
    print(evidence, report['tests'], report['success'])
    return 0 if report['success'] else 1


if __name__ == '__main__':
    sys.exit(main())
