#!/usr/bin/env python3
"""打包独立语言CLI、来源摘要、例子及许可材料，不安装或发布。"""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import tarfile

from install_release import MAX_MANIFEST, release_id, validate_manifest

ROOT = Path(__file__).resolve().parents[1]


def build(binary, licenses, provenance, version, output):
    release_id(version)
    files = {}

    def add(name, path, mode=0o644):
        if path.is_symlink() or not path.is_file():
            raise ValueError(f'输入不是普通文件: {path}')
        if name in files:
            raise ValueError(f'重复制品路径: {name}')
        files[name] = (path.read_bytes(), mode)

    add('bin/parrot-scheme-rust', binary, 0o755)
    add('provenance.json', provenance)
    json.loads(files['provenance.json'][0])
    for name in ['LICENSE-MIT', 'LICENSE-APACHE', 'LICENSE-BOOST', 'NOTICE', 'README.md']:
        add(name, ROOT / name)
    add('docs/RELEASE.md', ROOT / 'docs/RELEASE.md')
    for path in sorted((ROOT / 'examples').glob('*.ss')):
        add('examples/' + path.name, path)
    if licenses.is_symlink() or not licenses.is_dir():
        raise ValueError('许可材料必须是普通目录')
    for path in sorted(licenses.rglob('*')):
        if path.is_symlink():
            raise ValueError('许可材料不能含链接')
        if path.is_file():
            add('licenses/' + path.relative_to(licenses).as_posix(), path)
    if not all('licenses/' + name in files for name in ['inventory.json', 'sbom.spdx.json']):
        raise ValueError('缺少依赖清单或SPDX材料')
    manifest = validate_manifest({
        'schema_version': 1, 'release_id': version, 'executable': 'bin/parrot-scheme-rust',
        'files': {name: {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(), 'mode': mode}
                  for name, (data, mode) in sorted(files.items())}})
    encoded = (json.dumps(manifest, ensure_ascii=False, sort_keys=True, indent=2) + '\n').encode()
    if len(encoded) > MAX_MANIFEST:
        raise ValueError('制品清单过大')
    files['manifest.json'] = (encoded, 0o644)
    created = False
    try:
        with output.open('xb') as stream:
            created = True
            with gzip.GzipFile(filename='', mode='wb', fileobj=stream, mtime=0) as compressed:
                with tarfile.open(fileobj=compressed, mode='w', format=tarfile.USTAR_FORMAT) as archive:
                    for name, (data, mode) in sorted(files.items()):
                        member = tarfile.TarInfo(name)
                        member.size, member.mode, member.mtime = len(data), mode, 0
                        archive.addfile(member, io.BytesIO(data))
    except BaseException:
        if created:
            output.unlink(missing_ok=True)
        raise
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--licenses', required=True, type=Path)
    parser.add_argument('--provenance', required=True, type=Path)
    parser.add_argument('--release-id', required=True)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    try:
        manifest = build(args.binary, args.licenses, args.provenance, args.release_id, args.output)
    except (OSError, ValueError, tarfile.TarError) as error:
        parser.exit(1, f'打包失败: {error}\n')
    print(json.dumps({'release_id': manifest['release_id'], 'files': len(manifest['files']),
                      'archive_sha256': hashlib.sha256(args.output.read_bytes()).hexdigest()}, ensure_ascii=False))


if __name__ == '__main__':
    main()
