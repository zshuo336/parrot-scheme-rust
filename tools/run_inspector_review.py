#!/usr/bin/env python3
"""在冻结JVM与Rust之间逐字比较结构检查和有界预览，不在本机编译。"""
import argparse
import json
from pathlib import Path
import subprocess

from compat import digest
from jvm_cli_artifacts import current_cli_identity, probe_classpath
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端运行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--probe', choices=['inspector', 'compiler-depth', 'compiler-nesting'], default='inspector')
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖已有报告')
    before = source_digests()
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    output = ROOT / '.env/inspector-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    depth = args.probe == 'compiler-depth'
    nesting = args.probe == 'compiler-nesting'
    probe_name = 'CompilerNestingProbe' if nesting else 'CompilerDepthProbe' if depth else 'InspectorBoundaryProbe'
    probe = ROOT / 'tools' / (probe_name + '.java')
    commands = [
        ['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath, '-d', str(output), str(probe)],
        ['java', '-cp', str(output) + ':' + classpath, 'parrot.lang.scheme.' + probe_name],
        ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust', '--test', 'java_runtime',
         'java_interaction::compiler_nesting_' if nesting else 'java_interaction::compiler_depth_' if depth else 'java_interaction::inspector_',
         '--', '--test-threads=1', '--nocapture'],
    ]
    steps = []
    for command in commands:
        try:
            run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=240)
        except subprocess.TimeoutExpired as error:
            def decoded(value):
                return value.decode('utf-8', errors='replace') if isinstance(value, bytes) else value or ''
            steps.append({'command': command, 'exit_code': 124, 'stdout': decoded(error.stdout),
                          'stderr': decoded(error.stderr), 'timed_out': True})
            break
        steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    observations = []
    for step in steps[1:]:
        observations.append(dict(line.split('\t', 2)[1:] for line in step['stdout'].splitlines() if line.startswith('OBS\t')))
    names = sorted(set().union(*(set(items) for items in observations)))
    comparisons = [{'name': name, 'java': observations[0].get(name),
                    'rust': observations[1].get(name) if len(observations) > 1 else None}
                   for name in names]
    for case in comparisons:
        case['passed'] = case['java'] is not None and case['java'] == case['rust']
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = (len(steps) == 3 and all(step['exit_code'] == 0 for step in steps)
               and len(comparisons) == (15 if nesting else 8 if depth else 32) and all(case['passed'] for case in comparisons) and unchanged)
    report = {'schema_version': 1, 'success': success, 'tests': 1 if nesting else 2 if depth else 6, 'observations': comparisons,
              'steps': steps, 'source_unchanged': unchanged, 'source_digests': before,
              'jvm_reference': reference, 'probe_sha256': digest(probe), 'execution': context(),
              'scope': ('十五种语法包装各29个嵌套深度、435个程序的接受/错误分类矩阵及每次失败后恢复；一项Rust测试、十五项原始观察逐字比较，包含Reader限制和合成编译限制及精确边界。' if nesting else
                        '七种绑定形式各16个绑定数量边界、112个程序的接受/错误分类矩阵及每次失败后恢复，另六个宏展开顺序/遮蔽捕获/rest/续延重入场景；两项Rust测试、八项原始观察逐字对比，循环样本不冒充独立测试。' if depth else
                        '六组专项：标量预览、图预览、循环/共享/宽深结构、记录/哈希/五种端口状态、失败局部及编译拒绝保留、闭包及导入别名；32项双方原始文本逐字对照，端口检查不得调用用户回调。')}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'observations': len(comparisons),
                      'matched': sum(case['passed'] for case in comparisons)}))
    for step in steps:
        if step['exit_code']:
            print(step['stdout'][-3000:] + step['stderr'][-6000:])
    for case in comparisons:
        if not case['passed']:
            print(case['name'], {key: bytes.fromhex(case[key]).decode('utf-8') if case[key] is not None else None for key in ['java', 'rust']})
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
