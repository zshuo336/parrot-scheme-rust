#!/usr/bin/env python3
"""在正式修正版参考与当前Rust双配置上重放固定独立数值预期。"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare, MATH_PATCH
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
PRELUDE = '''(import (rnrs))
(define (decode bytes)
  (bytevector-ieee-double-ref (u8-list->bytevector bytes) 0 (endianness big)))
(define (encode n)
  (if (nan? n) 'nan
      (let ((b (make-bytevector 8)))
        (bytevector-ieee-double-set! b 0 n (endianness big))
        (bytevector-u64-ref b 0 (endianness big)))))
'''


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def expression(bits):
    return "(decode '(" + ' '.join(map(str, bytes.fromhex(bits))) + '))'


def health(actual, expected):
    reference = struct.unpack('>d', bytes.fromhex(expected))[0]
    if math.isnan(reference):
        return actual == 'nan'
    if not isinstance(actual, int):
        return False
    expected_bits = int(expected, 16)
    if reference == 0.0 or not math.isfinite(reference):
        return actual == expected_bits
    observed = struct.unpack('>d', actual.to_bytes(8, 'big'))[0]
    if not math.isfinite(observed) or observed == 0.0:
        return False
    def ordered(bits):
        return (~bits & ((1 << 64) - 1)) if bits >> 63 else bits | (1 << 63)
    return abs(ordered(actual) - ordered(expected_bits)) <= 4


def load_batch(identity):
    directory = ROOT / 'docs/progress/evidence' / identity
    summary = json.loads((directory / 'report.json').read_text())
    original = directory / 'raw.json'
    if not summary['passed'] or summary['source_sha256'] != sha(original):
        raise ValueError('固定父报告摘要或结果不符: ' + identity)
    return json.loads(original.read_text()), sha(original)


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    parent, parent_sha = load_batch('complex-exp-candidate-20261124-r04')
    special, special_sha = load_batch('complex-exp-special-candidate-20261124-r03')
    work = ROOT / '.env/deterministic-math-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm') / MATH_PATCH, work / 'jvm-sources')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    steps, cases = [], []
    groups = [('complex', parent['cases']), ('general', parent['general_cases']),
              ('special', special['cases'])]
    error = None
    java_build = None
    binaries = {}

    def run(command, environment=None):
        result = subprocess.run(list(map(str, command)), cwd=ROOT, env=environment,
                                text=True, capture_output=True, timeout=600)
        steps.append({'command': list(map(str, command)), 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if result.returncode:
            raise RuntimeError(result.stderr[-4000:])
        return result.stdout

    try:
        cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                      ROOT / '.env/jdk', work / 'java-build')
        commands = {'java': [ROOT / '.env/jdk/bin/java', '-cp', cp, 'JavaProbe']}
        for name, no_std in [('rust', False), ('rust_nostd', True)]:
            build_target = work / ('target-' + name)
            environment = dict(os.environ, CARGO_TARGET_DIR=str(build_target))
            run(['cargo', 'build', '--release', '--offline', '--locked', '--lib',
                 '-p', 'parrot-scheme-rust', *(['--no-default-features'] if no_std else [])], environment)
            binary = work / name
            run(['rustc', '--edition=2024', '-O', '--crate-name', name,
                 ROOT / 'crates/cli/src/probe.rs', '--extern',
                 'parrot_scheme_rust=' + str(build_target / 'release/libparrot_scheme_rust.rlib'),
                 '-L', 'dependency=' + str(build_target / 'release/deps'), '-o', binary], environment)
            binaries[name] = sha(binary)
            commands[name] = [binary]
        for domain, inputs in groups:
            for start in range(0, len(inputs), 16):
                batch = inputs[start:start + 16]
                program = work / f'{domain}-{start}.ss'
                lines = []
                for row in batch:
                    if domain == 'general':
                        body = '(encode (exp ' + expression(row['input_bits']) + '))'
                    else:
                        body = ('(let ((z (exp (make-rectangular '
                                + expression(row['real_bits']) + ' '
                                + expression(row['imaginary_bits']) + ')))) '
                                '(list (encode (real-part z)) (encode (imag-part z))))')
                    lines.append('(write ' + body + ') (newline)')
                program.write_text(PRELUDE + '\n'.join(lines) + '\n')
                observations = {}
                for name, command in commands.items():
                    observed = parse_probe(run([*command, program]))
                    output = observed['output'].splitlines()
                    if observed['error'] is not None or len(output) != len(batch):
                        raise ValueError('数值探针输出不完整: ' + domain + '/' + name)
                    observations[name] = [
                        [int(field) if field != 'nan' else field
                         for field in line.strip('()').split()] for line in output]
                for index, original in enumerate(batch):
                    expected = original['java_candidate']
                    expected = expected if isinstance(expected, list) else [expected]
                    values = {name: data[index] for name, data in observations.items()}
                    oracle = original.get('oracle_bits')
                    oracle = oracle if isinstance(oracle, list) else [oracle] if oracle else None
                    healthy = (oracle is None or all(
                        len(value) == len(oracle) and all(health(a, b) for a, b in zip(value, oracle))
                        for value in values.values()))
                    cases.append({'domain': domain, 'input': {key: original[key] for key in
                                  ['input_bits', 'real_bits', 'imaginary_bits'] if key in original},
                                  'expected': expected, 'oracle_bits': oracle, **values,
                                  'oracle_passed': healthy,
                                  'passed': healthy and all(value == expected for value in values.values())})
            print(json.dumps({'domain': domain, 'total': len(inputs),
                              'passed': sum(row['passed'] for row in cases if row['domain'] == domain)}), flush=True)
    except (RuntimeError, ValueError, subprocess.TimeoutExpired) as failure:
        error = str(failure)
    unchanged = before == source_digests() and frozen_unchanged()
    totals = {domain: {'tests': len(inputs), 'passed': sum(
        row['passed'] for row in cases if row['domain'] == domain)} for domain, inputs in groups}
    success = error is None and unchanged and all(row['tests'] == row['passed'] for row in totals.values())
    report = {'schema_version': 1, 'success': success, 'tests': len(cases), 'domains': totals,
              'harness_error': error, 'cases': cases, 'steps': steps,
              'java_reference_patch': reference, 'java_build': java_build,
              'source_digests': before, 'source_unchanged': unchanged,
              'binary_sha256': binaries, 'tool_sha256': sha(Path(__file__)), 'execution': context(),
              'parents': {'complex-exp-candidate-20261124-r04': parent_sha,
                          'complex-exp-special-candidate-20261124-r03': special_sha},
              'scope': '用户批准的正式确定性修正版参考与当前Rust std/no_std重放338复数、8218普通exp及80特殊值；固定500位mpmath旧oracle按原4ULP健康界限重新核验当前输出，未重新运行mpmath；三端及固定候选预期仍逐位相等，NaN仅核类别，不放宽正式差分或声称全域正确舍入。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'domains': totals, 'harness_error': error}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
