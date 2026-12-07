#!/usr/bin/env python3
"""将批次的任务关联补入唯一任务清单，保留状态、范围及原证据。"""
import argparse
import hashlib
import json
from pathlib import Path
import re

from progress_tracker import load_state

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端生成')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    state = load_state(ROOT)
    before_states = {t['id']: t['status'] for t in state['tasks']}
    path = ROOT / 'docs/TASKS.md'
    before = path.read_text()
    current = json.loads((ROOT / 'docs/progress/current.json').read_text())
    mapped = {}
    for batch in current['batches']:
        for task in batch['task_ids']:
            if task not in before_states:
                raise ValueError('证据引用未知任务: ' + task)
            mapped.setdefault(task, []).append(batch['id'])
    changes = []

    def reconcile(match):
        header, identity, body = match.groups()
        evidence = list(re.finditer(r'^证据：(.*)$', body, re.M))
        if len(evidence) != 1:
            raise ValueError(identity + '缺少唯一证据字段')
        evidence = evidence[0]
        previous = [] if evidence[1] == '无' else evidence[1].split(',')
        added = [item for item in mapped.get(identity, []) if item not in previous]
        if not added:
            return match[0]
        changes.append({'task': identity, 'added_evidence_ids': added})
        body = body[:evidence.start()] + '证据：' + ','.join(previous + added) + body[evidence.end():]
        return header + body

    updated = re.sub(r'(^### (T\d{2}-\d{2}) [^\n]+\n)(.*?)(?=^### |^## |\Z)',
                     reconcile, before, flags=re.M | re.S)
    backup = ROOT / '.runtime/progress-reconciliation' / (report.stem + '-TASKS.md')
    backup.parent.mkdir(parents=True, exist_ok=True)
    with backup.open('x') as stream:
        stream.write(before)
    path.write_text(updated)
    try:
        after = load_state(ROOT)
        if {t['id']: t['status'] for t in after['tasks']} != before_states:
            raise ValueError('任务集合或状态被意外改变')
    except Exception:
        path.write_text(before)
        raise
    data = {'schema_version': 1, 'success': not after['warnings'], 'tests': after['total'],
            'passed': after['total'], 'changed_tasks': len(changes),
            'added_links': sum(len(c['added_evidence_ids']) for c in changes),
            'changes': changes, 'warnings': after['warnings'],
            'before_sha256': hashlib.sha256(before.encode()).hexdigest(),
            'after_sha256': hashlib.sha256(updated.encode()).hexdigest(),
            'scope': '按批次task_ids补齐任务证据引用，保留任务集合、全部状态和原引用；失败报告仍保留，不将局部测试升级为完整任务通过。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
    print(json.dumps({k: data[k] for k in ['success', 'changed_tasks', 'added_links', 'warnings']}))
    return 0 if data['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
