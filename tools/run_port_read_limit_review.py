#!/usr/bin/env python3
"""远端核对端口全量/行读取的固有限额和失败后的逻辑消费位置。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from compat import build_java, parse_probe
from evidence_context import context
from jvm_reference_patch import frozen_unchanged, prepare
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def cases(include_line):
    rows = []
    for textual in [False, True]:
        kind = 'textual' if textual else 'binary'
        operation = 'get-string-all' if textual else 'get-bytevector-all'
        length = 'string-length' if textual else 'bytevector-length'
        unit = 'get-char' if textual else 'get-u8'
        fill = '(string-fill! buffer #\\a)' if textual else '(bytevector-fill! buffer 97)'
        tail = '122'
        next_unit = '(char->integer next)' if textual else 'next'
        set_tail = ('(string-set! buffer (- n 1) #\\z)' if textual else
                    '(bytevector-u8-set! buffer (- n 1) 122)')
        for count in [0, 1048575, 1048576, 1048577]:
            body = (f'(let* ((left {count}) (p (make-custom-{kind}-input-port "generated" '
                    '(lambda (buffer start count) (let ((n (min left count))) '
                    f'{fill} (when (and (> n 0) (= n left)) {set_tail}) '
                    '(set! left (- left n)) n)) #f #f #f))) '
                    f'(list (guard (c ((implementation-restriction-violation? c) (quote restriction))) '
                    f'(let ((result ({operation} p))) '
                    f'(if (eof-object? result) (quote eof) ({length} result)))) '
                    f'(let ((next ({unit} p))) (if (eof-object? next) (quote eof) {next_unit}))))')
            expected = ('(eof eof)' if count == 0 else
                        f'({count} eof)' if count <= 1048576 else f'(restriction {tail})')
            rows.append((f'{kind}/all/{count}', body, expected))
    if include_line:
        for count, newline, tail_count in [
            (0, False, 0), (1023, False, 0), (1024, False, 0), (1025, False, 0),
            (1048575, False, 0), (1048576, False, 0),
            (1048576, False, 2), (1048576, True, 2), (1048577, False, 2),
        ]:
            # 一字符生产器避免夹具先触发字符串构造固有限额；末尾z用于检查超限字符已消费。
            body = (f'(let* ((left {count}) (newline? {"#t" if newline else "#f"}) (tail {tail_count}) '
                    '(p (make-custom-textual-input-port "line" '
                    '(lambda (buffer start count) '
                    '(cond ((> left 0) (string-set! buffer start #\\a) (set! left (- left 1)) 1) '
                    '(newline? (set! newline? #f) (string-set! buffer start #\\newline) 1) '
                    '((> tail 0) (set! tail (- tail 1)) (string-set! buffer start #\\z) 1) '
                    '(else 0))) #f #f #f))) '
                    '(list (guard (c ((implementation-restriction-violation? c) (quote restriction))) '
                    '(let ((result (get-line p))) '
                    '(if (eof-object? result) (quote eof) (string-length result)))) '
                    '(let ((next (get-char p))) '
                    '(if (eof-object? next) (quote eof) (char->integer next)))))')
            expected = (f'({count if count else "eof"} eof)' if tail_count == 0 else
                        '(1048576 122)' if newline else '(restriction 122)')
            rows.append((f'textual/line/{count}/{newline}/tail-{tail_count}', body, expected))
    return rows


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--include-line', action='store_true')
    parser.add_argument('--expanded-budget', action='store_true')
    parser.add_argument('--line-only', action='store_true')
    parser.add_argument('--release', action='store_true', help='优化构建探针；不改变输入、资源预算或预期')
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/port-read-limit-review' / destination.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'), work / 'jvm')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline, ROOT / '.env/jdk', work / 'build')
    profile = ['--release'] if args.release else []
    target_dir = ROOT / '.env/target' / ('release' if args.release else 'debug')
    command = ['cargo', 'build', '--offline', '--locked', *profile, '--bin', 'scheme-probe']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
    steps = [dict(command=command, exit_code=build.returncode, stdout=build.stdout, stderr=build.stderr)]
    planned, records = cases(args.include_line), []
    java_class = 'JavaProbe'
    rust_probe = target_dir / 'scheme-probe'
    if args.line_only:
        planned = [row for row in cases(True) if '/line/' in row[0]]
    if args.expanded_budget:
        commands = [
            [str(ROOT / '.env/jdk/bin/javac'), '--release', '11', '-cp', cp, '-d', str(work),
             str(ROOT / 'tools/PortReadLimitProbe.java')],
            ['cargo', 'build', '--offline', '--locked', *profile, '-p', 'parrot-scheme-rust', '--lib'],
            ['rustc', '--edition=2024', *(['-O'] if args.release else []), '--crate-name', 'port_read_limit_probe',
             str(ROOT / 'tools/PortReadLimitProbe.rs'), '--extern',
             f'parrot_scheme_rust={target_dir}/libparrot_scheme_rust.rlib',
             '-L', f'dependency={target_dir}/deps', '-o', str(work / 'rust-probe')],
        ]
        for command in commands:
            result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
            steps.append(dict(command=command, exit_code=result.returncode,
                              stdout=result.stdout, stderr=result.stderr))
            if result.returncode:
                raise SystemExit(result.stderr)
        java_class, cp, rust_probe = 'PortReadLimitProbe', f'{work}:{cp}', work / 'rust-probe'
    if build.returncode == 0:
        for index, (identity, body, value) in enumerate(planned):
            program = '(import (rnrs) (rnrs mutable-strings)) ' + body
            path = work / f'{index}.ss'
            path.write_text(program + '\n')
            expected = dict(output='', values=[value], error=None, exit_status=None)
            row = dict(id=identity, program=program, expected=expected)
            for implementation, prefix in [
                ('java', [str(ROOT / '.env/jdk/bin/java'), '-Xmx1g', '-cp', cp, java_class]),
                ('rust', [str(rust_probe)]),
            ]:
                command = [*prefix, str(path)]
                try:
                    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=900)
                    steps.append(dict(command=command, exit_code=result.returncode,
                                      stdout=result.stdout, stderr=result.stderr))
                    row[implementation] = parse_probe(result.stdout) if result.returncode == 0 else None
                except subprocess.TimeoutExpired:
                    row[implementation] = dict(timed_out=True)
                except ValueError as error:
                    row[implementation] = dict(parse_error=str(error))
            row['passed'] = all(row[key] == expected for key in ['java', 'rust'])
            records.append(row)
            print(json.dumps(row, ensure_ascii=False), flush=True)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = dict(schema_version=1, success=len(records) == len(planned)
                  and all(r['passed'] for r in records) and unchanged and frozen,
                  tests=len(planned), passed=sum(r['passed'] for r in records), cases=records,
                  steps=steps, java_build=java_build, java_reference_patch=reference,
                  source_digests=before, source_unchanged=unchanged,
                  frozen_source_unchanged=frozen, execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  expanded_budget=args.expanded_budget,
                  profile='release' if args.release else 'debug',
                  probe_sources={name: hashlib.sha256((ROOT / 'tools' / name).read_bytes()).hexdigest()
                                 for name in ['PortReadLimitProbe.java', 'PortReadLimitProbe.rs']},
                  scope='冻结JVM端口1048576单元全量读取/行读取固有限额、边界EOF及超限后的逻辑消费位置。生成式回调避免夹具先触发字符串/字节向量构造限额；不代表R6RS统一容量或全域OOM保证。')
    with destination.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
