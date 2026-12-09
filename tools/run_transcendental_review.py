#!/usr/bin/env python3
"""远端固定binary64输入，逐位核对JVM与Rust初等函数；不放宽差异容差。"""
import argparse
import hashlib
import json
from pathlib import Path
import random
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_cli_artifacts import build_current_probe, current_cli_identity
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
SEED = 20261123
FUNCTIONS = ['flexp', 'fllog', 'flsin', 'flcos', 'fltan', 'flasin', 'flacos',
             'flatan', 'flsqrt']
GENERAL_FUNCTIONS = ['exp', 'log', 'sin', 'cos', 'tan', 'asin', 'acos', 'atan', 'sqrt']
PRELUDE = '''(import (rnrs))
(define (decode bytes)
  (bytevector-ieee-double-ref (u8-list->bytevector bytes) 0 (endianness big)))
(define (encode n)
  (if (nan? n) 'nan
      (let ((b (make-bytevector 8)))
        (bytevector-ieee-double-set! b 0 n (endianness big))
        (bytevector->u8-list b))))
'''


def arguments(random_inputs):
    values = [0, 1, 0x000fffffffffffff, 0x0010000000000000,
              0x3fe0000000000000, 0x3fefffffffffffff, 0x3ff0000000000000,
              0x3ff0000000000001, 0x4000000000000000, 0x400921fb54442d18,
              0x7fefffffffffffff, 0x7ff0000000000000, 0x7ff8000000000000]
    randomizer = random.Random(SEED)
    for _ in range(random_inputs):
        values.append(randomizer.getrandbits(64) & 0x7fffffffffffffff)
    for value in values:
        for bits in [value, value | (1 << 63)]:
            yield bits


def expression(bits):
    return "(decode '(" + ' '.join(map(str, bits.to_bytes(8, 'big'))) + '))'


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--random-inputs', type=int, default=256)
    parser.add_argument('--functions', nargs='+', choices=[*FUNCTIONS, *GENERAL_FUNCTIONS], default=FUNCTIONS)
    parser.add_argument('--java-patch', type=Path,
                        help='历史批次采用的独立补丁')
    parser.add_argument('--java-option', action='append', default=[],
                        help='显式JVM选项，仅用于实现差异诊断，写入原始命令及报告')
    parser.add_argument('--candidate-overlay', type=Path,
                        help='仅准备独立的sin/cos政策候选，不变更正式参考或批准状态')
    parser.add_argument('--release', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.random_inputs <= 65536:
        parser.error('随机输入数必须在0至65536范围')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/transcendental-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    historical = args.java_patch or args.candidate_overlay
    current = None if historical else current_cli_identity(ROOT)
    reference = (prepare(args.java_patch or Path('patches/jvm/assert-r6rs-return.patch'),
                         work / 'jvm-sources') if historical else None)
    candidate = None
    if args.candidate_overlay:
        overlay = (ROOT / args.candidate_overlay).resolve()
        allowed = ROOT / 'patches/jvm/deterministic-sincos-candidate.patch'
        if overlay != allowed:
            parser.error('仅允许登记的sin/cos政策候选补丁')
        original_sources = dict(reference['source_digests'])
        command = ['patch', '--batch', '--fuzz=0', '--no-backup-if-mismatch',
                   '-p1', '-i', str(overlay)]
        result = subprocess.run(command, cwd=reference['source_root'], capture_output=True,
                                text=True, timeout=30)
        if result.returncode:
            failure = {'schema_version': 1, 'success': False, 'tests': 0,
                       'stage': 'candidate-overlay-preparation',
                       'steps': [{'command': command, 'exit_code': result.returncode,
                                  'stdout': result.stdout, 'stderr': result.stderr}],
                       'java_reference_patch': reference,
                       'java_policy_candidate': {'patch': str(overlay.relative_to(ROOT)),
                           'sha256': hashlib.sha256(overlay.read_bytes()).hexdigest(),
                           'status': 'candidate-only', 'approved_as_reference': False},
                       'source_digests': before, 'source_unchanged': before == source_digests(),
                       'frozen_source_unchanged': frozen_unchanged(), 'execution': context(),
                       'scope': '候选补丁准备失败，未执行数学差分；不裁定语言行为。'}
            with target.open('x') as output:
                json.dump(failure, output, ensure_ascii=False, indent=2)
                output.write('\n')
            raise SystemExit('候选补丁不能精确应用: ' + result.stdout + result.stderr)
        patched_root = Path(reference['source_root'])
        effective = {str(path.relative_to(patched_root)): hashlib.sha256(path.read_bytes()).hexdigest()
                     for path in sorted(patched_root.rglob('*')) if path.is_file()}
        changed = {name for name in set(original_sources) | set(effective)
                   if original_sources.get(name) != effective.get(name)}
        if changed != {'core/src/main/java/parrot/lang/scheme/NumericLibrary.java'}:
            raise SystemExit('候选补丁范围不符: ' + str(sorted(changed)))
        candidate = {'patch': str(overlay.relative_to(ROOT)),
                     'sha256': hashlib.sha256(overlay.read_bytes()).hexdigest(),
                     'status': 'candidate-only', 'approved_as_reference': False,
                     'changed_files': sorted(changed), 'patch_command': command,
                     'patch_stdout': result.stdout}
        reference['source_digests'] = effective
    if historical:
        baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
        baseline['source_files'] = reference['source_digests']
        cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                     ROOT / '.env/jdk', ROOT / '.runtime/compat' / reference['patch_sha256']
                                     / (candidate['sha256'] if candidate else 'no-policy-overlay'))
    else:
        cp, java_build = build_current_probe(ROOT, work, current)
    command = ['cargo', 'build', '--offline', '--locked', '--bin', 'scheme-probe']
    if args.release:
        command.append('--release')
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [{'command': command, 'exit_code': build.returncode,
              'stdout': build.stdout, 'stderr': build.stderr}]
    if build.returncode:
        raise SystemExit(build.stderr)
    binary = ROOT / '.env/target' / ('release' if args.release else 'debug') / 'scheme-probe'
    cases, programs = [], []
    inputs = list(arguments(args.random_inputs))
    for name in args.functions:
        for start in range(0, len(inputs), 32):
            batch = inputs[start:start + 32]
            source = (PRELUDE + '(for-each (lambda (n) (write (encode (' + name
                      + ' n))) (newline)) (list ' + ' '.join(map(expression, batch)) + '))\n')
            program = work / 'case.ss'
            program.write_text(source)
            observed = {}
            program_index = len(programs)
            programs.append({'function': name, 'program': source,
                             'input_bits': [f'{bits:016x}' for bits in batch]})
            for implementation, executable in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), *args.java_option, '-cp', cp, 'JavaProbe']),
                ('rust', [str(binary)]),
            ]:
                command = [*executable, str(program)]
                run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=30)
                step = {'command': command, 'exit_code': run.returncode,
                        'implementation': implementation, 'program_index': program_index,
                        'stdout': run.stdout, 'stderr': run.stderr}
                try:
                    probe = parse_probe(run.stdout) if run.returncode == 0 else None
                except ValueError:
                    probe = None
                lines = probe['output'].splitlines() if probe is not None and probe['error'] is None else []
                observed[implementation] = lines if len(lines) == len(batch) else None
                steps.append(step)
            for index, bits in enumerate(batch):
                row = {'function': name, 'input_bits': f'{bits:016x}',
                       'program_index': program_index, 'output_line': index}
                for implementation in ['java', 'rust']:
                    lines = observed[implementation]
                    row[implementation] = lines[index] if lines is not None else None
                row['passed'] = row['java'] is not None and row['java'] == row['rust']
                cases.append(row)
        print(json.dumps({'function': name, 'completed': len(cases),
                          'failed': sum(not case['passed'] for case in cases)}), flush=True)
    candidate_unchanged = (candidate is None or
                           hashlib.sha256((ROOT / candidate['patch']).read_bytes()).hexdigest()
                           == candidate['sha256'])
    unchanged = before == source_digests() and candidate_unchanged
    frozen = frozen_unchanged() if historical else current == current_cli_identity(ROOT)
    report = {'schema_version': 1, 'success': all(row['passed'] for row in cases) and unchanged and frozen,
              'tests': len(cases), 'passed': sum(row['passed'] for row in cases),
              'failed': sum(not row['passed'] for row in cases), 'cases': cases,
              'programs': programs, 'steps': steps,
              'seed': SEED, 'java_build': java_build, 'java_reference_patch': reference,
              'java_policy_candidate': candidate, 'jvm_reference': current,
              'random_inputs': args.random_inputs, 'functions': args.functions,
              'release': args.release,
              'java_options': args.java_option,
              'source_digests': before, 'source_unchanged': unchanged,
              'frozen_source_unchanged': frozen,
              'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'execution': context(),
              'scope': ('独立数学政策候选，未经批准作为正式参考；通过不关闭正式兼容任务。' if candidate else '')
                       + f'{len(args.functions)}个单参初等函数，各{len(inputs)}个固定IEEE输入，比较输出八字节；NaN仅核对类别，不核对payload。输入含正负零、次正规数、1邻域、最大有限数、无穷及固定种子随机位模式；有限差分不构成全部binary64输入的正确舍入或标准符合性证明。'}
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'failed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
