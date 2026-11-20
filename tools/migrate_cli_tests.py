#!/usr/bin/env python3
"""仅在远端运行：把冻结 Java CLI 的完整批处理场景生成独立 Rust 进程测试。"""
import hashlib
import json
from pathlib import Path
import subprocess
from migrate_java_tests import rust_string

ROOT = Path(__file__).resolve().parents[1]


def main():
    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    frozen = ROOT / '.runtime/compat' / hashlib.sha256((ROOT / 'compat/java-baseline.json').read_bytes()).hexdigest() / 'sources'
    relative = 'cli/src/test/java/parrot/lang/scheme/cli/PackagedCliIT.java'
    source = frozen / relative
    if hashlib.sha256(source.read_bytes()).hexdigest() != baseline['source_files'][relative]:
        raise ValueError('冻结 CLI 测试源码摘要不匹配')
    runtime = ROOT / '.env/cli-test-catalog'
    runtime.mkdir(parents=True, exist_ok=True)
    jdk = ROOT / '.env/jdk/bin'
    subprocess.run([str(jdk / 'javac'), '-encoding', 'UTF-8', '-d', str(runtime), str(ROOT / 'tools/JavaCliCatalog.java')], check=True)
    catalog = json.loads(subprocess.check_output([str(jdk / 'java'), '-cp', str(runtime), 'JavaCliCatalog', str(source)], text=True))
    catalog['source_sha256'] = baseline['source_files'][relative]
    lines = ['// 从冻结 Java AST 生成；未知语句保留未迁移，禁止手工删除失败用例。', 'use super::Packaged;']
    methods = {m['id']: m for m in json.loads((ROOT / 'compat/java-tests.json').read_text())['methods']}
    groups = []
    for index, method in enumerate(catalog['methods']):
        name = f'java_packaged_{index:02}'
        lines.extend([f'#[test] fn {name}() {{', '    let fixture = Packaged::new();'])
        for filename, text in method['files'].items():
            lines.append(f'    fixture.source({rust_string(filename)}, {rust_string(text)});')
        for run in method['runs']:
            values = [str(run['status']), rust_string(run['input']), rust_string(run['errors']), rust_string(run['output'])]
            values.extend('&[' + ', '.join(map(rust_string, run[key])) + ']' for key in ['arguments', 'stderr_contains', 'absent'])
            lines.append('    fixture.execute(' + ', '.join(values) + ');')
        lines.append('}')
        groups.append({'method': method['method'], 'assertions': [int(a['id'].rsplit('/', 1)[1]) for a in methods[method['method']]['assertions']],
                       'rust_test': 'cli::packaged::' + name})
    target = ROOT / 'crates/cli/tests/support/java_packaged.rs'
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text('\n'.join(lines) + '\n')
    (ROOT / 'compat/cli-process-catalog.json').write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + '\n')
    (ROOT / 'compat/manual-cli-process-tests.json').write_text(json.dumps({'schema_version': 1, 'groups': groups}, ensure_ascii=False, indent=2) + '\n')
    print('已提取完整进程方法:', len(groups), '；保留未迁移:', len(catalog['unported']))


if __name__ == '__main__':
    main()
