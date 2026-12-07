#!/usr/bin/env python3
"""在指定远端核验项目跟踪结构、需求覆盖、依赖及固定证据。"""
import argparse
import hashlib
import json
from pathlib import Path

from evidence_context import context
from progress_tracker import load_state

ROOT = Path(__file__).resolve().parents[1]
REQUIREMENTS = {
    '独立命名目录及参考项目隔离': ['T00-02', 'T00-03', 'T05-02'],
    '全部语法语义及统一标准源代码': [f'T01-{i:02d}' for i in range(1, 11)] + ['T03-03', 'T04-01'],
    'Rust定制VM与运行时': ['T01-07', 'T02-02', 'T02-08'],
    '强扩展与Parrot嵌入': ['T05-01', 'T05-02', 'T05-03'],
    '端侧嵌入式MCU及RK3576': ['T04-02', 'T04-03', 'T04-04', 'T05-04', 'T05-05', 'T05-06'],
    '非业务语言原测试全面迁移': ['T03-01', 'T03-02', 'T03-03', 'T03-04', 'T03-05'],
    '最新JVM全面review': ['T00-04', 'T02-01'],
    '指定远端独立编译测试': ['T00-03'],
    '中文文档工业化验收': ['T06-01', 'T06-02', 'T06-04'],
    '完整任务计划验收证据与进度页面': ['T00-01', 'T06-03'],
}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许指定远端测试')
    parser = argparse.ArgumentParser()
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    checks = []
    state = load_state(ROOT)
    checks.append({'name': '任务范围、依赖DAG、计划镜像及证据合同', 'passed': not state['warnings']})
    ids = {t['id'] for t in state['tasks']}
    for name, members in REQUIREMENTS.items():
        checks.append({'name': name, 'passed': set(members).issubset(ids), 'task_ids': members})
    checks.append({'name': '允许文档均存在', 'passed': all(d['available'] for d in state['documents'])})
    for batch in state['notes']['batches']:
        report = ROOT / batch['report']
        value = json.loads(report.read_text())
        raw = report.parent / value['raw_report']
        checks.append({'name': batch['id'] + '原始副本摘要',
                       'passed': hashlib.sha256(raw.read_bytes()).hexdigest() == value['source_sha256']})
    template = ROOT / '.runtime/tools/project-progress-tracker/assets/template/docs/progress/PROJECT_TODO.html'
    page = (ROOT / 'docs/progress/PROJECT_TODO.html').read_bytes()
    layout_fix = b'.overview>div{min-width:0}main{overflow-wrap:anywhere}\n'
    checks.append({'name': '页面保留原技能模板，仅增加已登记的长摘要窄屏修复',
                   'passed': page.count(layout_fix) == 1
                   and page.replace(layout_fix, b'') == template.read_bytes()})
    report = {'schema_version': 1, 'passed': all(c['passed'] for c in checks),
              'tests': len(checks), 'checks': checks, 'total_tasks': len(ids),
              'states': state['states'], 'execution': context(),
              'scope': '需求到42项任务、执行计划、范围、依赖及固定证据的完整追踪结构验证；不裁定语言或设备交付。'}
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT)
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({k: report[k] for k in ['passed', 'tests', 'total_tasks', 'states']}, ensure_ascii=False))
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
