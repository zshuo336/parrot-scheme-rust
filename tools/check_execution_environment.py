#!/usr/bin/env python3
"""只读核对指定远端的工具链、缓存和冻结参考来源。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile

from current_jvm import current_manifest
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端运行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    execution = context()
    private = ROOT / '.env'
    checks = []
    expected = {'RUSTUP_HOME': 'rustup', 'CARGO_HOME': 'cargo',
                'CARGO_TARGET_DIR': 'target', 'JAVA_HOME': 'jdk', 'TMPDIR': 'tmp'}
    for name, subdirectory in expected.items():
        actual = Path(os.environ.get(name, '/')).resolve()
        checks.append({'name': name, 'path': str(actual),
                       'passed': actual == (private / subdirectory).resolve() and actual.is_dir()})
    for executable in ['cargo', 'rustc', 'rustup', 'java', 'javac']:
        located = shutil.which(executable)
        actual = Path(located).resolve() if located else None
        checks.append({'name': executable, 'path': str(actual),
                       'passed': actual is not None and actual.is_relative_to(private.resolve())})
    run = subprocess.run(['rustc', '--print', 'sysroot'], capture_output=True, text=True, timeout=10)
    sysroot = Path(run.stdout.strip()).resolve()
    checks.append({'name': 'Rust sysroot', 'path': str(sysroot),
                   'passed': run.returncode == 0 and sysroot.is_relative_to(private.resolve())})
    manifest = current_manifest()
    inventory = json.loads(manifest.read_bytes())
    archive = manifest.with_name('input.tar')
    with tarfile.open(archive, 'r:') as tree:
        hashes = {m.name: hashlib.sha256(tree.extractfile(m).read()).hexdigest()
                  for m in tree.getmembers() if m.isreg()}
    mismatches = sorted(k for k in hashes.keys() | inventory['files'].keys()
                        if hashes.get(k) != inventory['files'].get(k))
    checks.append({'name': '冻结参考源码摘要', 'files': len(inventory['files']),
                   'upstream': inventory['upstream'], 'revision': inventory['base_commit'],
                   'mismatches': mismatches, 'passed': not mismatches and
                   hashlib.sha256(archive.read_bytes()).hexdigest() == inventory['archive_sha256']})
    report = {'schema_version': 1, 'success': all(item['passed'] for item in checks),
              'tests': len(checks), 'checks': checks, 'execution': execution,
              'scope': '指定远端的执行目录、五个隔离环境路径、五个工具实际路径、Rust sysroot 与当前 JVM 整库归档。'}
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests']}, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
