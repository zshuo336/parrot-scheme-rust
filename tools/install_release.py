#!/usr/bin/env python3
"""将语言CLI制品安装到显式指定的独立前缀，原子切换版本并支持回滚。"""
import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile

MAX_FILES = 4096
MAX_BYTES = 128 << 20
MAX_MANIFEST = 1 << 20
SIGNER = 'parrot-scheme-release'
SIGNATURE_NAMESPACE = 'parrot-scheme-rust-release-v1'


def release_id(value):
    if not isinstance(value, str) or not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}', value):
        raise ValueError('制品编号非法')
    return value


def relative_path(value):
    if not isinstance(value, str) or not value:
        raise ValueError('制品路径为空')
    path = PurePosixPath(value)
    if path.is_absolute() or any(part in ('', '.', '..') for part in value.split('/')) or '\\' in value:
        raise ValueError('制品路径必须是规范的相对路径')
    return path


def validate_manifest(manifest):
    if not isinstance(manifest, dict) or type(manifest.get('schema_version')) is not int or manifest['schema_version'] != 1:
        raise ValueError('制品清单版本非法')
    release_id(manifest.get('release_id'))
    files = manifest.get('files')
    if not isinstance(files, dict) or not files or len(files) > MAX_FILES:
        raise ValueError('制品文件清单非法')
    total = 0
    for name, metadata in files.items():
        relative_path(name)
        if (name == 'manifest.json' or name.startswith('manifest.json/')
                or not isinstance(metadata, dict)):
            raise ValueError('制品清单递归或字段非法')
        size, digest = metadata.get('bytes'), metadata.get('sha256')
        if type(size) is not int or size < 0 or size > MAX_BYTES:
            raise ValueError('制品文件大小非法')
        if not isinstance(digest, str) or not re.fullmatch(r'[a-f0-9]{64}', digest):
            raise ValueError('制品文件摘要非法')
        if type(metadata.get('mode')) is not int or metadata['mode'] not in (0o644, 0o755):
            raise ValueError('制品文件权限非法')
        total += size
        if any(parent.as_posix() in files for parent in PurePosixPath(name).parents if parent != PurePosixPath('.')):
            raise ValueError('制品文件与目录路径冲突')
    if total > MAX_BYTES:
        raise ValueError('制品总大小超过上限')
    executable = str(relative_path(manifest.get('executable')))
    if executable not in files or files[executable]['mode'] != 0o755:
        raise ValueError('缺少可执行入口')
    return manifest


def unique_json(data):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError('JSON字段重复')
            result[key] = value
        return result

    return json.loads(data, object_pairs_hook=unique)


def decode_manifest(data):
    if len(data) > MAX_MANIFEST:
        raise ValueError('制品清单过大')
    return validate_manifest(unique_json(data))


@contextmanager
def archive_input(path, signature, allowed_signers):
    if (signature is None) != (allowed_signers is None):
        raise ValueError('签名文件和受信发布者清单必须同时提供')
    with path.open('rb') as source:
        if signature is None:
            yield source
            return
        # 签名覆盖整个压缩包。解包读取同一私有快照，避免两次打开源文件。
        with tempfile.TemporaryFile() as snapshot:
            remaining = MAX_BYTES + MAX_MANIFEST + MAX_FILES * 2048 + (1 << 20)
            while block := source.read(1 << 20):
                remaining -= len(block)
                if remaining < 0:
                    raise ValueError('签名制品的压缩大小超过上限')
                snapshot.write(block)
            snapshot.seek(0)
            result = subprocess.run(
                ['ssh-keygen', '-Y', 'verify', '-f', str(allowed_signers.absolute()),
                 '-I', SIGNER, '-n', SIGNATURE_NAMESPACE, '-s', str(signature.absolute())],
                stdin=snapshot, capture_output=True,
            )
            if result.returncode:
                raise ValueError('制品签名或受信发布者校验失败')
            snapshot.seek(0)
            yield snapshot


def read_archive(path, *, signature=None, allowed_signers=None):
    with archive_input(Path(path), signature, allowed_signers) as stream, tarfile.open(fileobj=stream, mode='r:gz') as archive:
        members = {}
        for member in archive:
            relative_path(member.name)
            if member.name in members or not member.isfile() or member.size < 0 or member.size > MAX_BYTES:
                raise ValueError('制品含重复路径、链接、目录或超大文件')
            members[member.name] = member
            if len(members) > MAX_FILES + 1 or sum(item.size for item in members.values()) > MAX_BYTES + MAX_MANIFEST:
                raise ValueError('制品文件数量或总大小超过上限')
        if 'manifest.json' not in members or members['manifest.json'].size > MAX_MANIFEST:
            raise ValueError('缺少或超大制品清单')
        with archive.extractfile(members['manifest.json']) as stream:
            manifest = decode_manifest(stream.read(MAX_MANIFEST + 1))
        if set(members) != set(manifest['files']) | {'manifest.json'}:
            raise ValueError('制品文件与清单不一致')
        payload = {}
        for name, metadata in manifest['files'].items():
            member = members[name]
            if member.size != metadata['bytes']:
                raise ValueError('制品文件大小与清单不一致')
            with archive.extractfile(member) as stream:
                data = stream.read(metadata['bytes'] + 1)
            if len(data) != metadata['bytes'] or hashlib.sha256(data).hexdigest() != metadata['sha256']:
                raise ValueError('制品文件摘要不匹配')
            payload[name] = data
        return manifest, payload


def no_symlink(path):
    if path.is_symlink():
        raise ValueError('安装目录不能是符号链接')


def validate_prefix(prefix):
    if not prefix.is_absolute() or '..' in prefix.parts:
        raise ValueError('安装前缀必须是不含父级跳转的绝对路径')
    for path in [*reversed(prefix.parents), prefix]:
        no_symlink(path)


def sync_directory(path):
    descriptor = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def validate_installed(directory):
    no_symlink(directory)
    path = directory / 'manifest.json'
    no_symlink(path)
    if path.stat().st_size > MAX_MANIFEST or stat.S_IMODE(path.stat().st_mode) != 0o644:
        raise ValueError('已安装清单大小或权限非法')
    manifest = decode_manifest(path.read_bytes())
    if directory.name != manifest['release_id']:
        raise ValueError('已安装版本编号与目录不符')
    actual = set()
    for path in directory.rglob('*'):
        no_symlink(path)
        if path.is_file():
            actual.add(path.relative_to(directory).as_posix())
    if actual != set(manifest['files']) | {'manifest.json'}:
        raise ValueError('已安装版本文件集合不符')
    for name, metadata in manifest['files'].items():
        path = directory.joinpath(*PurePosixPath(name).parts)
        info = path.stat()
        if not stat.S_ISREG(info.st_mode) or stat.S_IMODE(info.st_mode) != metadata['mode']:
            raise ValueError('已安装文件类型或权限不匹配')
        if info.st_size != metadata['bytes'] or hashlib.sha256(path.read_bytes()).hexdigest() != metadata['sha256']:
            raise ValueError('已安装版本文件摘要不匹配')
    return manifest


@contextmanager
def locked(prefix):
    validate_prefix(prefix)
    missing = [path for path in [*reversed(prefix.parents), prefix] if not path.exists()]
    prefix.mkdir(parents=True, exist_ok=True)
    for path in missing:
        sync_directory(path)
        sync_directory(path.parent)
    lock_path = prefix / '.install.lock'
    descriptor = os.open(lock_path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    with os.fdopen(descriptor, 'r+') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        no_symlink(prefix / 'versions')
        (prefix / 'versions').mkdir(exist_ok=True)
        sync_directory(prefix)
        yield


def state(prefix):
    path = prefix / 'active.json'
    no_symlink(path)
    if not path.exists():
        return {'schema_version': 1, 'current': None, 'previous': None}
    if path.stat().st_size > MAX_MANIFEST:
        raise ValueError('安装状态过大')
    result = unique_json(path.read_bytes())
    if (not isinstance(result, dict) or set(result) != {'schema_version', 'current', 'previous'}
            or type(result['schema_version']) is not int or result['schema_version'] != 1):
        raise ValueError('安装状态版本非法')
    for key in ['current', 'previous']:
        if result[key] is not None:
            release_id(result[key])
    if result['current'] is None or result['current'] == result['previous']:
        raise ValueError('安装状态指向无效版本')
    return result


def publish(prefix, current, previous):
    value = {'schema_version': 1, 'current': current, 'previous': previous}
    descriptor, temporary = tempfile.mkstemp(prefix='.active-', dir=prefix)
    try:
        with os.fdopen(descriptor, 'w', encoding='utf-8') as stream:
            json.dump(value, stream, sort_keys=True)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, prefix / 'active.json')
        sync_directory(prefix)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    return value


def install(prefix, archive, *, signature=None, allowed_signers=None):
    manifest, payload = read_archive(archive, signature=signature, allowed_signers=allowed_signers)
    with locked(prefix):
        old = state(prefix)
        if old['current'] is not None:
            validate_installed(prefix / 'versions' / old['current'])
        version = manifest['release_id']
        destination = prefix / 'versions' / version
        if destination.exists() or destination.is_symlink():
            if validate_installed(destination) != manifest:
                raise ValueError('相同制品编号对应不同内容，拒绝覆盖')
        else:
            temporary = Path(tempfile.mkdtemp(prefix='.staging-', dir=prefix / 'versions'))
            try:
                for name, data in payload.items():
                    path = temporary.joinpath(*PurePosixPath(name).parts)
                    path.parent.mkdir(parents=True, exist_ok=True)
                    with path.open('xb') as stream:
                        stream.write(data)
                        os.fchmod(stream.fileno(), manifest['files'][name]['mode'])
                        stream.flush()
                        os.fsync(stream.fileno())
                with (temporary / 'manifest.json').open('x') as stream:
                    json.dump(manifest, stream, sort_keys=True)
                    stream.write('\n')
                    os.fchmod(stream.fileno(), 0o644)
                    stream.flush()
                    os.fsync(stream.fileno())
                for path in sorted((path for path in temporary.rglob('*') if path.is_dir()),
                                   key=lambda path: len(path.parts), reverse=True):
                    sync_directory(path)
                sync_directory(temporary)
                os.rename(temporary, destination)
                sync_directory(destination.parent)
            finally:
                if temporary.exists():
                    shutil.rmtree(temporary)
        if old['current'] == version:
            return old
        return publish(prefix, version, old['current'])


def rollback(prefix):
    with locked(prefix):
        old = state(prefix)
        if old['previous'] is None:
            raise ValueError('没有可回滚版本')
        validate_installed(prefix / 'versions' / old['current'])
        validate_installed(prefix / 'versions' / old['previous'])
        return publish(prefix, old['previous'], old['current'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['verify', 'install', 'rollback', 'current'])
    parser.add_argument('--archive', type=Path)
    parser.add_argument('--prefix', type=Path)
    parser.add_argument('--signature', type=Path, help='OpenSSH 分离签名')
    parser.add_argument('--allowed-signers', type=Path, help='从独立受信渠道取得的 OpenSSH 发布者清单')
    args = parser.parse_args()
    try:
        if args.action in ('verify', 'install') and args.archive is None:
            parser.error('verify/install需要--archive')
        if args.action != 'verify' and args.prefix is None:
            parser.error('install/rollback/current需要--prefix')
        signing = dict(signature=args.signature, allowed_signers=args.allowed_signers)
        if args.action not in ('verify', 'install') and any(signing.values()):
            parser.error('发布者验证适用于 verify 和 install')
        if args.action == 'verify':
            print(json.dumps(read_archive(args.archive, **signing)[0], ensure_ascii=False))
        elif args.action == 'install':
            print(json.dumps(install(args.prefix.absolute(), args.archive, **signing), ensure_ascii=False))
        elif args.action == 'rollback':
            print(json.dumps(rollback(args.prefix.absolute()), ensure_ascii=False))
        else:
            with locked(args.prefix.absolute()):
                active = state(args.prefix)
                if active['current'] is None:
                    raise ValueError('没有活动版本')
                directory = args.prefix / 'versions' / active['current']
                manifest = validate_installed(directory)
                print((directory / manifest['executable']).absolute())
    except (ValueError, OSError, tarfile.TarError, KeyError) as error:
        parser.exit(1, f'安装失败: {error}\n')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
