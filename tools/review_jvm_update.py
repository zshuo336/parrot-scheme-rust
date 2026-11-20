#!/usr/bin/env python3
"""只在远端审计新 JVM 快照；保留旧基线，不把清单登记当作兼容通过。"""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--java-root', type=Path, required=True)
    parser.add_argument('--revision', required=True)
    args = parser.parse_args()
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('此审计只允许在指定远端执行')
    archive = ROOT / 'compat/history/2026-11-18'
    archive.mkdir(parents=True, exist_ok=True)
    for path in [ROOT / 'compat/java-baseline.json', ROOT / 'compat/java-tests.json',
                 ROOT / 'compat/cli-process-catalog.json']:
        dest = archive / path.name
        if not dest.exists():
            shutil.copy2(path, dest)
    evidence = ROOT / 'docs/evidence/history/2026-11-18'
    evidence.mkdir(parents=True, exist_ok=True)
    for path in (ROOT / 'docs/evidence').glob('*.json'):
        if not (evidence / path.name).exists():
            shutil.copy2(path, evidence / path.name)
    old = json.loads((archive / 'java-baseline.json').read_text())['source_files']
    current = {}
    for folder in ['core/src', 'cli/src', 'testkit/r6rs', 'testkit/java', 'docs/reference']:
        current.update({str(p.relative_to(args.java_root)): sha(p)
                        for p in sorted((args.java_root / folder).rglob('*')) if p.is_file()})
    for name in ['pom.xml', 'core/pom.xml', 'cli/pom.xml']:
        current[name] = sha(args.java_root / name)
    changes = [{'path': path, 'kind': '新增' if path not in old else '删除' if path not in current else '修改',
                'before_sha256': old.get(path), 'after_sha256': current.get(path)}
               for path in sorted(old.keys() | current.keys()) if old.get(path) != current.get(path)]
    categories = {}
    for change in changes:
        path = change['path']
        category = ('核心实现' if path.startswith('core/src/main/') else
                    '核心测试' if path.startswith('core/src/test/') else
                    'CLI实现' if path.startswith('cli/src/main/') else
                    'CLI测试' if path.startswith('cli/src/test/') else
                    '语言语料' if path.startswith('testkit/r6rs/') else
                    '公开探针' if path.startswith('testkit/java/') else '构建与参考资料')
        categories[category] = categories.get(category, 0) + 1
    report = {'schema_version': 1, 'timestamp': datetime.datetime.now(datetime.timezone.utc).isoformat(),
              'revision': args.revision, 'source_root': str(args.java_root), 'files': current,
              'total_changes': len(changes), 'categories': categories, 'changes': changes,
              'review_complete': False, 'alignment_complete': False}
    dest = ROOT / 'docs/evidence/jvm-update-inventory.json'
    dest.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({key: report[key] for key in ['revision', 'total_changes', 'categories']}, ensure_ascii=False))


if __name__ == '__main__':
    main()
