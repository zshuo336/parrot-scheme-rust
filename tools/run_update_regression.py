#!/usr/bin/env python3
"""仅在远端运行 JVM 更新回归，保留失败原文与源码一致性证据。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def source_digests(root=ROOT):
    paths = [root / 'Cargo.toml', root / 'Cargo.lock']
    for directory in ('crates', 'third_party', 'patches/numeric'):
        paths.extend((root / directory).rglob('*'))
    paths.append(root / '.cargo/scheme-dependencies.toml')
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(paths) if p.is_file()}


def matches_reference_sources(reference, current):
    crates = {name: sha for name, sha in current.items() if name.startswith('crates/')}
    if 'source_digests' in reference:
        return reference['source_digests'] == current and reference.get('rust_sources', crates) == crates
    return (not any(name.startswith(('third_party/', 'patches/numeric/'))
                    or name == '.cargo/scheme-dependencies.toml' for name in current)
            and reference.get('rust_sources') == crates)


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端运行')
    parser = argparse.ArgumentParser()
    parser.add_argument('--fast', action='store_true')
    parser.add_argument('--filter', default='')
    parser.add_argument('--suite', choices=['language', 'runtime', 'unit', 'cli', 'native', 'file-close'], default='language')
    parser.add_argument('--no-default-features', action='store_true')
    parser.add_argument('--report', type=Path, default=Path('docs/evidence/jvm-update-regression.json'))
    args = parser.parse_args()
    if args.fast and args.suite != 'language':
        parser.error('--fast只适用于language套件')
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    command = ['cargo', 'test', '--offline', '--locked', '-p',
               'parrot-scheme-rust-cli' if args.suite == 'cli' else 'parrot-scheme-rust',
               *(['--no-default-features'] if args.no_default_features else []),
               *(['--lib'] if args.suite == 'unit' else
                 ['--test', 'language' if args.suite == 'native' else
                  'file_close' if args.suite == 'file-close' else 'java_' + args.suite]),
               args.filter, '--', '--format=terse']
    skipped = []
    if args.fast:
        skipped = ['callbackdatumreadertest_tokenandnestinglimits',
                   'proceduraltransformertest_malformedtransformersandunwrappedsymbolsarerejected_6']
        for name in skipped:
            command.extend(['--skip', name])
    before = context()
    sources = source_digests()
    result = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=900)
    after = context()
    summary = re.search(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;.*?(\d+) filtered out;', result.stdout)
    failures = re.findall(r'^---- (\S+) stdout ----$', result.stdout, re.MULTILINE)
    report = {'command': command, 'exit_code': result.returncode, 'execution': before,
              'success': result.returncode == 0 and summary is not None and int(summary[2]) > 0 and int(summary[3]) == 0 and int(summary[4]) == 0 and sources == source_digests(),
              'scope': f'限定套件{args.suite}，no_default_features={args.no_default_features}，过滤条件{args.filter!r}；只裁定本次实际执行的测试，不裁定完整交付。',
              'source_digests': sources, 'source_unchanged': sources == source_digests(),
              'execution_after': after, 'development_exclusions': skipped,
              'passed': int(summary[2]) if summary else None,
              'failed': int(summary[3]) if summary else None,
              'tests': int(summary[2]) + int(summary[3]) if summary else 0,
              'ignored': int(summary[4]) if summary else None,
              'filtered': int(summary[5]) if summary else None,
              'failures': failures, 'stdout': result.stdout, 'stderr': result.stderr}
    target = destination
    target.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print({key: report[key] for key in ['passed', 'failed', 'ignored', 'filtered', 'exit_code']})
    if not summary:
        print(result.stderr[-6000:])
    print('报告:', target)
    return 0 if report['success'] else (result.returncode or 1)


if __name__ == '__main__':
    raise SystemExit(main())
