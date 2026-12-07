#!/usr/bin/env python3
"""在指定远端安装摘要固定的Parrot源码快照，不引用活动工作区。"""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('快照只允许在指定远端安装')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    args = parser.parse_args()
    archive = (ROOT / args.archive).resolve()
    archive.relative_to(ROOT / '.runtime')
    baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
    if hashlib.sha256(archive.read_bytes()).hexdigest() != baseline['archive_sha256']:
        raise SystemExit('Parrot快照归档摘要不符')
    destination = ROOT / baseline['snapshot']
    destination.mkdir(parents=True, exist_ok=True)
    files = {}
    with tarfile.open(archive) as source:
        if source.pax_headers.get('comment') != baseline['revision']:
            raise SystemExit('Git归档提交身份不符')
        for member in source.getmembers():
            if member.isfile():
                stream = source.extractfile(member)
                expected = hashlib.sha256(stream.read()).hexdigest()
                files[member.name] = expected
                target = destination / member.name
                target.resolve().relative_to(destination.resolve())
                if target.exists() and hashlib.sha256(target.read_bytes()).hexdigest() != expected:
                    raise SystemExit('拒绝覆盖已变动快照文件: ' + member.name)
        source.extractall(destination, filter='data')
    manifest = destination.parent / (baseline['revision'] + '.json')
    manifest.write_text(json.dumps({'baseline': baseline, 'files': files}, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'revision': baseline['revision'], 'archive_sha256': baseline['archive_sha256'],
                      'snapshot': str(destination)}, ensure_ascii=False))


if __name__ == '__main__':
    main()
