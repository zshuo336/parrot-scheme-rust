#!/usr/bin/env python3
"""远端核对Vm、Engine和交互会话的默认文件能力及显式撤销。"""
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


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/engine-file-policy' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    reference = prepare(Path('patches/jvm/assert-upstream-worktree-20261124.patch'), work / 'jvm')
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    baseline['source_files'] = reference['source_digests']
    cp, java_build, _ = build_java(Path(reference['source_root']), baseline,
                                 ROOT / '.env/jdk', work / 'java-build')
    commands = [
        ['cargo', 'build', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--lib'],
        ['rustc', '--edition=2024', '--crate-name', 'engine_file_policy_probe',
         str(ROOT / 'tools/EngineFilePolicyProbe.rs'), '--extern',
         f'parrot_scheme_rust={ROOT}/.env/target/debug/libparrot_scheme_rust.rlib',
         '-L', f'dependency={ROOT}/.env/target/debug/deps', '-o', str(work / 'rust-probe')],
    ]
    steps, records = [], []
    for command in commands:
        run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
        steps.append(dict(command=command, exit_code=run.returncode,
                          stdout=run.stdout, stderr=run.stderr))
        if run.returncode:
            raise SystemExit(run.stderr)
    fixture = work / 'fixture.txt'
    fixture.write_text('fixture\n', encoding='utf-8')
    for identity, body, value in [
        ('exists', f'(file-exists? {json.dumps(str(fixture))})', '#t'),
        ('missing', f'(file-exists? {json.dumps(str(work / "absent"))})', '#f'),
        ('read', f'(call-with-input-file {json.dumps(str(fixture))} get-line)', '"fixture"'),
    ]:
        source = '(import (rnrs)) ' + body
        program = work / (identity + '.ss')
        program.write_text(source + '\n')
        expected = dict(output='', values=[value], error=None, exit_status=None)
        row = dict(id=identity, program=source, expected=expected, observed={})
        implementations = [('java', [str(ROOT / '.env/jdk/bin/java'), '-cp', cp, 'JavaProbe'])]
        implementations.extend((mode, [str(work / 'rust-probe'), mode])
                               for mode in ['vm', 'engine', 'interaction', 'explicit-os', 'disabled'])
        for name, prefix in implementations:
            command = [*prefix, str(program)]
            run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=60)
            steps.append(dict(command=command, exit_code=run.returncode,
                              stdout=run.stdout, stderr=run.stderr))
            try:
                observed = parse_probe(run.stdout) if run.returncode == 0 else None
            except ValueError:
                observed = None
            mode_expected = (dict(output='', values=[], error='unsupported', exit_status=None)
                             if name == 'disabled' else expected)
            row['observed'][name] = dict(result=observed, expected=mode_expected,
                                         passed=observed == mode_expected)
        row['passed'] = all(value['passed'] for value in row['observed'].values())
        records.append(row)
    unchanged, frozen = before == source_digests(), frozen_unchanged()
    report = dict(schema_version=1, tests=3, cases=records,
                  passed=sum(row['passed'] for row in records), steps=steps,
                  success=len(records) == 3 and all(row['passed'] for row in records) and unchanged and frozen,
                  source_digests=before, source_unchanged=unchanged,
                  frozen_source_unchanged=frozen, java_reference_patch=reference,
                  java_build=java_build, execution=context(),
                  tool_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
                  probe_sha256=hashlib.sha256((ROOT / 'tools/EngineFilePolicyProbe.rs').read_bytes()).hexdigest(),
                  scope='三种只读文件操作，分别核对冻结JVM、Rust默认Vm/Engine/Interaction及显式OS文件系统；显式None必须继续拒绝。使用远端私有夹具，不据此推导文件沙箱、访问授权或no_std默认提供OS。')
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed']}))
    for row in records:
        for name, observation in row['observed'].items():
            if not observation['passed']:
                print(json.dumps(dict(case=row['id'], mode=name, **observation)))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
