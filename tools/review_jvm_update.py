#!/usr/bin/env python3
"""在指定远端核对当前 JVM 归档，逐文件列出相对上一份工作区快照的变化。"""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile

from current_jvm import ROOT, current_manifest


def inventory(manifest_path):
    runtime = (ROOT / '.runtime').resolve(strict=True)
    manifest_path = manifest_path.resolve(strict=True)
    manifest_path.relative_to(runtime)
    if manifest_path.name != 'input.json':
        raise ValueError('工作区快照清单必须是 input.json')
    raw = manifest_path.read_bytes()
    manifest = json.loads(raw)
    archive = manifest_path.with_name('input.tar').resolve(strict=True)
    archive.relative_to(manifest_path.parent)
    with archive.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
        if manifest['kind'] != 'working-tree' or digest != manifest['archive_sha256']:
            raise ValueError('工作区归档摘要或类型与清单不符')
        stream.seek(0)
        files, modes = {}, {}
        with tarfile.open(fileobj=stream, mode='r:') as tree:
            for member in tree:
                if not member.isfile() or member.name in files:
                    raise ValueError(f'归档成员类型错误或重复 {member.name}')
                with tree.extractfile(member) as contents:
                    files[member.name] = hashlib.file_digest(contents, 'sha256').hexdigest()
                modes[member.name] = member.mode
    if not files or files != manifest['files'] or modes != manifest['modes']:
        raise ValueError('实际文件内容、执行权限或文件名与快照不符')
    identity = {k: manifest[k] for k in ('upstream', 'base_commit', 'archive_sha256', 'status')}
    identity.update(manifest_sha256=hashlib.sha256(raw).hexdigest(), file_count=len(files))
    return identity, {name: (digest, modes[name]) for name, digest in files.items()}


def changes(before, after):
    rows = []
    for name in sorted(before.keys() | after.keys()):
        old, new = before.get(name), after.get(name)
        if old == new:
            continue
        kind = '新增' if old is None else '删除' if new is None else '修改'
        rows.append(dict(path=name, kind=kind,
                         before_sha256=old[0] if old else None, before_mode=old[1] if old else None,
                         after_sha256=new[0] if new else None, after_mode=new[1] if new else None))
    return rows


def compare_snapshots(previous_snapshot):
    active = current_manifest()
    if previous_snapshot.resolve(strict=True) == active.resolve(strict=True):
        raise ValueError('上一份快照与当前快照指向同一份清单')
    previous, before = inventory(previous_snapshot)
    current, after = inventory(active)
    if previous['upstream'] != current['upstream']:
        raise ValueError('两个快照必须来自同一 JVM 上游')
    delta = changes(before, after)
    if current_manifest() != active or hashlib.sha256(active.read_bytes()).hexdigest() != current['manifest_sha256']:
        raise ValueError('核对期间当前 JVM 快照发生变化')
    return dict(schema_version=2, success=True, previous=previous, current=current,
                tests=len(after), total_changes=len(delta), changes=delta,
                scope='逐文件核对 JVM 归档、内容和执行权限。语言兼容性由对应执行报告验收。')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--previous-snapshot', required=True, type=Path, help='同一 JVM 上游的上一份 input.json')
    parser.add_argument('--report', required=True, type=Path, help='写入 docs/evidence 内的新报告')
    args = parser.parse_args()
    if ROOT != Path.home() / 'parrot/lang/scheme':
        parser.error('只允许在指定远端执行')
    try:
        target = (ROOT / args.report).resolve()
        target.relative_to(ROOT / 'docs/evidence')
        previous_snapshot = (ROOT / args.previous_snapshot).resolve(strict=True)
        report = compare_snapshots(previous_snapshot)
        report['previous_snapshot'] = str(previous_snapshot.relative_to(ROOT))
        with target.open('x', encoding='utf-8') as output:
            output.write(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    except (KeyError, OSError, ValueError, tarfile.TarError) as exc:
        parser.exit(1, f'JVM 更新清单生成失败 {exc}\n')
    print(f"{report['previous']['base_commit'][:8]} → {report['current']['base_commit'][:8]}，"
          f"当前 {report['tests']} 个文件，变化 {report['total_changes']} 个")


if __name__ == '__main__':
    main()
