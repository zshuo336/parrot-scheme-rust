"""在私有目录建立显式修正版参考；原冻结树与原项目保持只读。"""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
EXPECTED_CHANGES = {
    'core/src/main/java/parrot/lang/scheme/Compiler.java',
    'core/src/test/java/parrot/lang/scheme/CoreSyntaxControlContractTest.java',
}
PATCHES = {
    'assert-r6rs-return.patch': 1,
    'assert-upstream-worktree-20261124.patch': 2,
    'assert-deterministic-math-20261124.patch': 2,
}
MATH_PATCH = 'assert-deterministic-math-20261124.patch'
MATH_PATCH_SHA256 = '3e337eb7b368be890cb5fce0a272c7115e767b73f4242f2c1cb62999f388f8e0'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def frozen_unchanged():
    original = ROOT / '.runtime/upstream-jvm/2026-11-20'
    inventory = json.loads((ROOT / 'docs/evidence/jvm-update-inventory.json').read_text())
    return inventory['files'] == {name: digest(original / name) for name in inventory['files']}


def prepare(patch, destination):
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise ValueError('修正版参考只允许在指定远端生成')
    patch = (ROOT / patch).resolve()
    patch.relative_to(ROOT / 'patches/jvm')
    if patch.name not in PATCHES:
        raise ValueError('未登记的JVM参考补丁')
    expected_changes = set(EXPECTED_CHANGES)
    if patch.name == MATH_PATCH:
        if digest(patch) != MATH_PATCH_SHA256:
            raise ValueError('正式确定性数学补丁摘要不符')
        expected_changes.update({
            'core/src/main/java/parrot/lang/scheme/ComplexNumbers.java',
            'core/src/main/java/parrot/lang/scheme/NumericLibrary.java',
        })
    destination = destination.resolve()
    destination.relative_to(ROOT / '.env')
    if destination.exists():
        raise ValueError('参考副本已存在，必须使用新批次')
    original = ROOT / '.runtime/upstream-jvm/2026-11-20'
    inventory = json.loads((ROOT / 'docs/evidence/jvm-update-inventory.json').read_text())
    before = {name: digest(original / name) for name in inventory['files']}
    if before != inventory['files']:
        raise ValueError('冻结来源摘要不符')
    shutil.copytree(original, destination)
    argv = ['patch', '--batch', '--fuzz=0', '--no-backup-if-mismatch', '-p1', '-i', str(patch)]
    run = subprocess.run(argv, cwd=destination, text=True, capture_output=True, timeout=30)
    if run.returncode:
        raise ValueError('补丁不能精确应用: ' + run.stdout + run.stderr)
    after = {str(p.relative_to(destination)): digest(p) for p in sorted(destination.rglob('*')) if p.is_file()}
    changed = {name for name in set(before) | set(after) if before.get(name) != after.get(name)}
    if changed != expected_changes:
        raise ValueError('补丁修改范围不符: ' + str(sorted(changed)))
    if not frozen_unchanged():
        raise ValueError('原冻结树发生变化')
    return {'parent_revision': inventory['revision'], 'patch': str(patch.relative_to(ROOT)),
            'patch_sha256': digest(patch), 'source_root': str(destination),
            'source_digests': after, 'changed_files': sorted(changed),
            'additional_junit_methods': PATCHES[patch.name], 'frozen_source_unchanged': True,
            'patch_stdout': run.stdout}
