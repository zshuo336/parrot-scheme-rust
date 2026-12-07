#!/usr/bin/env python3
"""仅在远端运行：把冻结 Java CLI 的完整批处理场景生成独立 Rust 进程测试。"""
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
from current_jvm import extract_current
from migrate_java_tests import rust_string

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('CLI 迁移只允许在指定远端运行')
    relative = 'cli/src/test/java/parrot/lang/scheme/cli/PackagedCliIT.java'
    jdk = ROOT / '.env/jdk/bin'
    with tempfile.TemporaryDirectory(dir=ROOT / '.env') as runtime:
        frozen, manifest = extract_current(runtime)
        source = frozen / relative
        if hashlib.sha256(source.read_bytes()).hexdigest() != manifest['files'][relative]:
            raise ValueError('冻结 CLI 测试源码摘要不匹配')
        subprocess.run([jdk / 'javac', '-encoding', 'UTF-8', '-d', runtime,
                        ROOT / 'tools/JavaCliCatalog.java', ROOT / 'tools/JavaTestCatalog.java'], check=True)
        java = [jdk / 'java', '-cp', runtime]
        catalog = json.loads(subprocess.check_output([*java, 'JavaCliCatalog', source]))
        assertions = json.loads(subprocess.check_output([*java, 'JavaTestCatalog', frozen]))
    catalog['source_sha256'] = manifest['files'][relative]
    catalog['archive_sha256'] = manifest['archive_sha256']
    lines = ['// 从冻结 Java AST 生成；未知语句保留未迁移，禁止手工删除失败用例。', 'use super::Packaged;']
    methods = {m['id']: m for m in assertions['methods']}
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
