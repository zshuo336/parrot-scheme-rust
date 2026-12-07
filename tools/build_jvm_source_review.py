#!/usr/bin/env python3
"""核对人工文件审查记录的冻结摘要，并显式列出未登记实现文件。"""
import argparse
import hashlib
import json
from pathlib import Path
import re

from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史 JVM 证据，当前验收入口见 docs/REMOTE_BUILD.md')
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖报告')
    baseline_path = ROOT / 'compat/java-baseline.json'
    baseline = json.loads(baseline_path.read_text())
    source_root = ROOT / baseline['java_root']
    inventory = {name: digest for name, digest in baseline['source_files'].items()
                 if '/src/main/java/' in name and name.endswith('.java')}
    document = ROOT / 'docs/JVM-FILE-REVIEW.md'
    text = document.read_text()
    headings = re.findall(r'^### (\w+\.java)$', text, re.MULTILINE)
    entries = re.findall(r'^### (\w+\.java)\n\n冻结摘要：`([0-9a-f]{64})`。\n\n(.*?)(?=\n##|\Z)',
                         text, re.MULTILINE | re.DOTALL)
    checks = [{'name': '每个审查标题都有一份摘要及记录',
               'passed': len(entries) == len(headings) and bool(entries)},
              {'name': '审查标题不重复', 'passed': len(set(headings)) == len(headings)}]
    reviewed = []
    for name, digest, assessment in entries:
        matches = [path for path in inventory if Path(path).name == name]
        path = matches[0] if len(matches) == 1 else None
        valid = (path is not None and digest == inventory[path] and
                 sha(source_root / path) == digest and len(assessment.strip()) >= 100)
        checks.append({'name': name, 'passed': valid})
        reviewed.append({'path': path, 'sha256': digest, 'assessment': assessment.strip(),
                         'record_valid': valid})
    frozen_valid = all((source_root / name).is_file() and sha(source_root / name) == digest
                       for name, digest in baseline['source_files'].items())
    checks.append({'name': '完整冻结树摘要未变', 'passed': frozen_valid})
    reviewed_paths = {entry['path'] for entry in reviewed if entry['record_valid']}
    remaining = sorted(set(inventory) - reviewed_paths)
    report = {'schema_version': 1, 'execution': context(),
              'success': all(check['passed'] for check in checks), 'checks': checks,
              'baseline_sha256': sha(baseline_path), 'review_document_sha256': sha(document),
              'implementation_files': len(inventory), 'reviewed_files': len(reviewed_paths),
              'remaining_files': remaining, 'reviews': reviewed,
              'all_files_have_review_records': not remaining,
              'frozen_source_unchanged': frozen_valid,
              'scope': '人工文件审查记录及冻结SHA256的结构校验；不评价审查质量或所有输入行为等价，剩余文件单列，结构通过不关闭完整审查任务。'}
    with destination.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in
                     ['success', 'implementation_files', 'reviewed_files',
                      'all_files_have_review_records', 'frozen_source_unchanged']}), flush=True)
    print('未登记文件:', len(remaining), flush=True)
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
