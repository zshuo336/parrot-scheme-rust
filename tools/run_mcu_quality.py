#!/usr/bin/env python3
"""在指定远端核对独立固件各配置格式及Clippy，保留失败和输入不变性。"""
import argparse
import json
import subprocess
from pathlib import Path

from evidence_context import context
from run_mcu_emulation import sha

ROOT = Path(__file__).resolve().parents[1]


def inputs():
    return {str(path.relative_to(ROOT)): sha(path)
            for directory in ['crates', 'examples/mcu-qemu']
            for path in sorted((ROOT / directory).rglob('*')) if path.is_file()}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许指定远端')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    path = (ROOT / args.report).resolve()
    path.relative_to(ROOT / 'docs/evidence')
    if path.exists():
        parser.error('拒绝覆盖报告')
    before = inputs()
    manifest = ['--manifest-path', 'examples/mcu-qemu/Cargo.toml']
    commands = [['cargo', 'fmt', *manifest, '--', '--check']]
    commands += [['cargo', 'clippy', '--offline', '--locked', *manifest,
                  '--target', 'thumbv7em-none-eabihf',
                  *(['--features', features] if features else []), '--', '-D', 'warnings']
                 for features in ['', 'internal-heap', 'oom-fail-stop', 'internal-heap,oom-fail-stop', 'base-profile']]
    steps = []
    for command in commands:
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        print(json.dumps({'command': command, 'exit_code': result.returncode}), flush=True)
    unchanged = before == inputs()
    report = {'schema_version': 1, 'success': unchanged and all(s['exit_code'] == 0 for s in steps),
              'tests': len(steps), 'passed': sum(s['exit_code'] == 0 for s in steps),
              'steps': steps, 'input_digests': before, 'source_unchanged': unchanged,
              'execution': context(), 'scope': '独立MCU格式及四feature组合Clippy，不代替固件语义或设备验收。'}
    with path.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: report[k] for k in ['success', 'tests', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
