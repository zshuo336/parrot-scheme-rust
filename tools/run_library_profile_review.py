#!/usr/bin/env python3
"""验收显式标准库配置，保留各配置真实执行数量及源码不变性。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许指定远端')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    before = source_digests()
    tool = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    steps = []
    for release in [False, True]:
        for no_std in [False, True]:
            for target in [['--test', 'library_profiles'], ['--lib', 'library_set::tests::']]:
                command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                           *(['--release'] if release else []),
                           *(['--no-default-features'] if no_std else []), *target,
                           '--', '--format=pretty']
                result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=600)
                summary = re.search(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', result.stdout)
                passed = bool(result.returncode == 0 and summary and int(summary[1]) > 0
                              and int(summary[2]) == int(summary[3]) == 0)
                step = {'command': command, 'exit_code': result.returncode, 'passed': passed,
                        'tests': int(summary[1]) if summary else 0,
                        'stdout': result.stdout, 'stderr': result.stderr}
                steps.append(step)
                print(json.dumps({k: step[k] for k in ['command', 'passed', 'tests']}), flush=True)
    unchanged = before == source_digests() and tool == hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    data = {'schema_version': 1, 'success': unchanged and all(step['passed'] for step in steps),
            'tests': sum(step['tests'] for step in steps), 'steps': steps,
            'passed': sum(step['tests'] for step in steps if step['passed']),
            'source_digests': before, 'source_unchanged': unchanged,
            'tool_sha256': tool, 'execution': context(),
            'scope': '标准库选择的std/no_std及debug/release四配置：集成行为与完整VM对照、全部库的逐值导出、'
                     '传递私有依赖、宏VM和eval、导入绕过拒绝、隐式程序重绑定和驻留代码缩减。'
                     '同一用例四配置不计为四种语义，不证明映像链接裁剪、全域OOM或真机容量。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: data[k] for k in ['success', 'tests', 'passed', 'source_unchanged']}))
    return 0 if data['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
