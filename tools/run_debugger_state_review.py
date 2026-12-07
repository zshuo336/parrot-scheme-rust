#!/usr/bin/env python3
"""在远端核对提交前暂停及清除历史后的重复事件合同。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity, probe_classpath
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = {'entry-pause-retained': 'true', 'entry-pump-still-paused': 'true',
            'entry-result': '42', 'trace-first-pause': 'true', 'trace-first-count': '1',
            'trace-cleared-same-event': '0', 'trace-result': '42',
            'cancel-failure-code': 'cancelled', 'cancel-paused': 'false',
            'cancel-failure-snapshot': 'true', 'cancel-next-paused': 'false',
            'cancel-result': '42'}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('仅允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧报告')
    work = ROOT / '.env/debugger-state-review' / target.stem
    work.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    tools = [ROOT / 'tools' / (f'DebuggerStateProbe.{extension}') for extension in ['java', 'rs']]
    tools.append(Path(__file__))
    tool_sources = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in tools}
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    commands = [
        ['javac', '--release', '11', '-cp', classpath, '-d', str(work), str(tools[0])],
        ['cargo', 'build', '--offline', '--locked', '--release', '-p', 'parrot-scheme-rust', '--lib'],
        ['rustc', '--edition=2024', '-O', '--crate-name', 'debugger_state_probe', str(tools[1]),
         '--extern', f'parrot_scheme_rust={ROOT}/.env/target/release/libparrot_scheme_rust.rlib',
         '-L', f'dependency={ROOT}/.env/target/release/deps', '-o', str(work / 'rust-probe')],
        ['java', '-cp', f'{work}:{classpath}', 'DebuggerStateProbe'],
        [str(work / 'rust-probe')],
    ]
    steps = []
    for command in commands:
        try:
            run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=300)
            step = {'command': command, 'exit_code': run.returncode,
                    'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timed_out': True,
                    'stdout': str(error.stdout), 'stderr': str(error.stderr)}
        steps.append(step)
        if step['exit_code']:
            print(str(step)[-3000:], flush=True)
            break
    observed = {}
    if len(steps) == 5 and all(s['exit_code'] == 0 for s in steps):
        for name, step in zip(['java', 'rust'], steps[-2:]):
            observed[name] = dict(line.split('\t', 1) for line in step['stdout'].splitlines())
    cases = [{'id': name, 'expected': expected,
              **{implementation: observed.get(implementation, {}).get(name) for implementation in ['java', 'rust']},
              'passed': all(observed.get(implementation, {}).get(name) == expected for implementation in ['java', 'rust'])}
             for name, expected in EXPECTED.items()]
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT) and all(
        hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == digest for name, digest in tool_sources.items())
    success = all(c['passed'] for c in cases) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(cases),
              'passed': sum(c['passed'] for c in cases), 'cases': cases, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged, 'tool_sources': tool_sources,
              'jvm_reference': reference, 'execution': context(),
              'scope': '公开交互会话：提交前设置的暂停在提交和pump后保留，恢复后返回42；'
                       '断点在同一指令记录一次trace，clearHistory不重置事件去重，恢复一指令不重新记录。'
                       '暂停时取消保留失败快照但清除暂停和单步状态，下一次提交可直接运行。'
                       '十二项观察逐项核对冻结JVM、Rust与独立预期，不比较VM指令布局，不替代完整调试合同。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'cases']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
