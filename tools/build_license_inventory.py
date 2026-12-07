#!/usr/bin/env python3
"""在指定远端生成锁定依赖的许可证原文清单、SPDX SBOM及Unicode来源证据。"""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tomllib
from urllib.parse import quote
from urllib.request import urlopen
import zipfile

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, value):
    with path.open('x', encoding='utf-8') as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write('\n')


def numeric_origin(directory, temporary):
    source = json.loads((ROOT / 'third_party/num-bigint-origin.json').read_bytes())
    patch = ROOT / 'patches/numeric/num-bigint-0.4.8-fallible-copy.patch'
    archives = [path for path in (ROOT / '.env/cargo/registry/cache').glob('*/num-bigint-0.4.8.crate')
                if sha(path) == source['original_registry']]
    if not archives or sha(patch) != source['patch_sha256']:
        raise ValueError('数值依赖的原始 crate 或补丁摘要不匹配')
    modified = {'src/biguint.rs': [source['base_file'], source['patched_file']],
                **source.get('additional_files', {})}
    replay = temporary / 'numeric-origin'
    (replay / 'src').mkdir(parents=True)
    expected = {}
    with tarfile.open(archives[0], 'r:gz') as original:
        for member in original:
            if not member.isfile():
                continue
            name = Path(member.name).relative_to(directory.name).as_posix()
            data = original.extractfile(member).read()
            expected[name] = hashlib.sha256(data).hexdigest()
            if name in modified:
                (replay / name).parent.mkdir(parents=True, exist_ok=True)
                (replay / name).write_bytes(data)
    if any(expected.get(name) != before for name, (before, _) in modified.items()):
        raise ValueError('原始大整数源码摘要不符')
    subprocess.run(['git', 'apply', str(patch)], cwd=replay, check=True)
    for name in modified:
        expected[name] = sha(replay / name)
    paths = list(directory.rglob('*'))
    actual = {path.relative_to(directory).as_posix(): sha(path) for path in paths if path.is_file()}
    if (any(path.is_symlink() for path in paths) or actual != expected
            or any(expected[name] != after for name, (_, after) in modified.items())
            or any(actual.get(name) != value for name, value in source['licenses'].items())):
        raise ValueError('第三方数值依赖与锁定原件及补丁重放不相符')
    return archives[0], {**source, 'verified_files': len(actual)}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--id', required=True)
    parser.add_argument('--manifest', choices=['language', 'parrot', 'mcu'], default='language')
    parser.add_argument('--parrot-candidate', type=Path, help='显式应用独立许可候选，不改变冻结来源或原适配器')
    parser.add_argument('--fetch-missing-notices', action='store_true', help='允许获取显式固定Git提交及摘要的缺失许可正文')
    args = parser.parse_args()
    if args.parrot_candidate and args.manifest != 'parrot':
        parser.error('独立Parrot许可候选仅适用于parrot清单')
    if not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9_-]*', args.id):
        parser.error('清单编号非法')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖旧报告')
    destination = ROOT / 'docs/licenses' / args.id
    destination.mkdir(parents=True, exist_ok=False)
    temporary = ROOT / '.env/license-inventory' / args.id
    temporary.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    manifest_path = ROOT / {'parrot': 'adapters/parrot/Cargo.toml',
                            'language': 'Cargo.toml',
                            'mcu': 'examples/mcu-qemu/Cargo.toml'}[args.manifest]
    lock_path = manifest_path.with_name('Cargo.lock')
    inputs = {str(path.relative_to(ROOT)): sha(path) for path in [manifest_path, lock_path]}
    parrot_candidate, candidate_manifest = None, None
    if args.parrot_candidate:
        from parrot_license_candidate import licensed_manifest, validate
        candidate_path = (ROOT / args.parrot_candidate).resolve()
        parrot_candidate = validate(candidate_path)
        candidate_manifest = licensed_manifest(parrot_candidate, temporary / 'adapter')
        manifest_path = candidate_manifest
        lock_path = manifest_path.with_name('Cargo.lock')
        for path in [candidate_path, ROOT / 'compat/parrot-license-policy.json',
                     ROOT / parrot_candidate['patch']]:
            inputs[str(path.relative_to(ROOT))] = sha(path)
    supplement_path = ROOT / 'compat/license-supplements.json'
    supplements = json.loads(supplement_path.read_text())['packages']
    inputs[str(supplement_path.relative_to(ROOT))] = sha(supplement_path)
    bundled_path = ROOT / 'compat/bundled-sources.json'
    inputs[str(bundled_path.relative_to(ROOT))] = sha(bundled_path)
    bundled_sources = []
    for source in json.loads(bundled_path.read_text())['sources']:
        directory = (ROOT / source['cache_directory']).resolve()
        directory.relative_to(ROOT / '.env')
        derived = {}
        for filename in [*source['derived_files'], source['notice']]:
            path = (ROOT / filename).resolve()
            path.relative_to(ROOT)
            inputs[filename] = sha(path)
            text = path.read_text()
            derived[filename] = {'sha256': sha(path),
                                 'notice_preserved': source['copyright'] in text
                                 and source['permission'] in text}
        files, issues = [], []
        for filename, expected in source['files'].items():
            if not re.fullmatch(r'[a-zA-Z0-9_.-]+', filename) or filename in ('.', '..'):
                raise ValueError('随附来源文件名非法')
            if not re.fullmatch(r'[a-f0-9]{64}', expected):
                raise ValueError('随附来源摘要非法')
            cache = directory / filename
            url = source['upstream'] + filename
            if not cache.exists() and args.fetch_missing_notices:
                if source['upstream'] != 'https://netlib.org/fdlibm/':
                    raise ValueError('随附来源下载地址未登记')
                with urlopen(url, timeout=30) as response:
                    data = response.read((1 << 20) + 1)
                if len(data) > 1 << 20 or hashlib.sha256(data).hexdigest() != expected:
                    raise ValueError('随附来源下载摘要或大小不符')
                directory.mkdir(parents=True, exist_ok=True)
                with cache.open('xb') as stream:
                    stream.write(data)
            actual = sha(cache) if cache.is_file() else None
            verified = actual == expected
            notice = False
            if verified:
                text = cache.read_text()
                notice = source['copyright'] in text and source['permission'] in text
                copied = destination / 'sources' / source['name'] / filename
                copied.parent.mkdir(parents=True, exist_ok=True)
                copied.write_bytes(cache.read_bytes())
            if not verified or not notice:
                issues.append('来源摘要或原许可缺失: ' + filename)
            files.append({'filename': filename, 'url': url, 'sha256': actual,
                          'expected_sha256': expected, 'notice_preserved': notice,
                          'passed': verified and notice})
        if not all(item['notice_preserved'] for item in derived.values()):
            issues.append('派生源码或NOTICE未保留原许可')
        bundled_sources.append({'name': source['name'], 'derived_files': derived,
                                'files': files, 'issues': issues, 'passed': not issues})
    parrot_sources, parrot_root, parrot_archive_sha = {}, None, None
    if args.manifest == 'parrot':
        parrot_baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
        parrot_root = ROOT / parrot_baseline['snapshot']
        parrot_archive = ROOT / '.runtime/parrot-source.tar'
        parrot_archive_sha = sha(parrot_archive)
        if parrot_archive_sha != parrot_baseline['archive_sha256']:
            raise ValueError('Parrot归档摘要不匹配')
        with tarfile.open(parrot_archive) as archive_content:
            if archive_content.pax_headers.get('comment') != parrot_baseline['revision']:
                raise ValueError('Parrot归档提交身份不符')
            for member in archive_content:
                if member.isfile():
                    with archive_content.extractfile(member) as original:
                        parrot_sources[member.name] = hashlib.sha256(original.read()).hexdigest()
        if parrot_candidate:
            parrot_root = ROOT / parrot_candidate['source_directory']
            parrot_sources = parrot_candidate['effective_files']
    steps = []

    def run(command):
        try:
            result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=180)
            step = {'command': command, 'exit_code': result.returncode,
                    'stdout': result.stdout, 'stderr': result.stderr}
        except subprocess.TimeoutExpired as failure:
            def text(value):
                return value.decode(errors='replace') if isinstance(value, bytes) else value or ''
            step = {'command': command, 'exit_code': 124, 'stdout': text(failure.stdout),
                    'stderr': text(failure.stderr), 'timed_out': True}
        steps.append(step)
        return step

    metadata_run = run(['cargo', 'metadata', '--offline', '--locked', '--format-version', '1',
                        '--manifest-path', str(manifest_path)])
    metadata = json.loads(metadata_run['stdout']) if metadata_run['exit_code'] == 0 else None
    lock = tomllib.loads(lock_path.read_text())
    checksums = {(package['name'], package['version'], package.get('source')): package.get('checksum')
                 for package in lock['package']}
    packages, spdx_packages, relationships, root_licenses = [], [], [], []
    for name in ['LICENSE-MIT', 'LICENSE-APACHE', 'LICENSE-BOOST', 'NOTICE']:
        path = ROOT / name
        root_licenses.append({'path': name, 'sha256': sha(path) if path.is_file() else None,
                              'passed': path.is_file() and path.stat().st_size > 100})
        if path.is_file():
            (destination / name).write_bytes(path.read_bytes())
    if metadata is not None:
        ids = {package['id']: 'SPDXRef-' + re.sub(r'[^a-zA-Z0-9.-]', '-', package['name'] + '-' + package['version'])
               for package in metadata['packages']}
        if len(set(ids.values())) != len(ids):
            raise ValueError('SPDX包标识碰撞')
        workspace = set(metadata['workspace_members'])
        for package in metadata['packages']:
            name, version = package['name'], package['version']
            local = package['id'] in workspace
            manifest = Path(package['manifest_path'])
            directory = manifest.parent
            own = package['source'] is None and (directory.is_relative_to(ROOT / 'crates')
                                                  or directory.is_relative_to(ROOT / 'adapters')
                                                  or directory == ROOT / 'examples/mcu-qemu'
                                                  or candidate_manifest is not None
                                                  and manifest == candidate_manifest)
            files, issues, archive_sha256 = [], [], None
            declared = package.get('license')
            numeric = None
            if not declared:
                issues.append('缺少声明的SPDX许可证表达式')
            if own:
                files = [dict(item) for item in root_licenses]
                if any(not item['passed'] for item in root_licenses):
                    issues.append('项目许可证正文或NOTICE缺失')
            else:
                snapshot = (package['source'] is None and parrot_root is not None
                            and directory.is_relative_to(parrot_root))
                expected = checksums.get((name, version, package['source']))
                archive = (None if snapshot else ROOT / '.env/cargo/registry/cache'
                           / directory.parent.name / f'{name}-{version}.crate')
                if directory == ROOT / 'third_party/num-bigint-0.4.8' and package['source'] is None:
                    archive, numeric = numeric_origin(directory, temporary)
                    expected = numeric['original_registry']
                archive_sha256 = parrot_archive_sha if snapshot else sha(archive) if archive.is_file() else None
                if snapshot:
                    for source in directory.rglob('*'):
                        if source.is_file() and sha(source) != parrot_sources.get(source.relative_to(parrot_root).as_posix()):
                            issues.append(f'Parrot快照文件摘要不匹配: {source.relative_to(parrot_root)}')
                elif not expected or archive_sha256 != expected:
                    issues.append('缓存crate归档与Cargo.lock校验值不匹配')
                else:
                    with tarfile.open(archive, 'r:gz') as archive_content:
                        with archive_content.extractfile(f'{name}-{version}/Cargo.toml') as original:
                            if hashlib.sha256(original.read()).hexdigest() != sha(manifest):
                                issues.append('注册表Cargo.toml与锁定归档不符')
                candidates = [path for path in directory.iterdir() if path.is_file()
                              and path.name.lower().startswith(('license', 'copying', 'notice', 'unlicense', 'copyright', 'authors'))]
                if package.get('license_file'):
                    candidates.append(directory / package['license_file'])
                license_directory = directory / 'LICENSES'
                if license_directory.is_dir():
                    candidates.extend(path for path in license_directory.rglob('*') if path.is_file())
                for path in sorted(set(candidates)):
                    relative = path.relative_to(directory)
                    path.resolve().relative_to(directory.resolve())
                    original_sha = sha(path)
                    # Cargo注册表不保证保留逐文件checksum清单，直接核对锁定归档成员。
                    expected_file = None
                    if snapshot:
                        expected_file = parrot_sources.get(path.relative_to(parrot_root).as_posix())
                    elif archive.is_file() and archive_sha256 == expected:
                        with tarfile.open(archive, 'r:gz') as archive_content:
                            try:
                                member = archive_content.getmember(f'{name}-{version}/{relative.as_posix()}')
                                if member.isfile():
                                    with archive_content.extractfile(member) as original:
                                        expected_file = hashlib.sha256(original.read()).hexdigest()
                            except KeyError:
                                pass
                    verified = original_sha == expected_file
                    if not verified:
                        issues.append(f'许可证原文摘要不匹配: {relative}')
                    copied = destination / 'cargo' / f'{name}-{version}' / relative
                    copied.parent.mkdir(parents=True, exist_ok=True)
                    copied.write_bytes(path.read_bytes())
                    files.append({'path': str(copied.relative_to(destination)),
                                  'upstream_path': relative.as_posix(), 'sha256': original_sha,
                                  'verified_against_source_archive': verified and not (snapshot and parrot_candidate),
                                  'verified_against_license_candidate': verified and bool(snapshot and parrot_candidate)})
                supplement = supplements.get(name + '@' + version)
                if not files and supplement and not snapshot and archive_sha256 == expected:
                    try:
                        repository = supplement['repository']
                        revision = supplement['git_revision']
                        if (repository != package.get('repository')
                                or not re.fullmatch(r'https://github.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', repository)
                                or not re.fullmatch(r'[a-f0-9]{40}', revision)):
                            raise ValueError('补充许可的仓库或提交身份非法')
                        with tarfile.open(archive, 'r:gz') as archive_content:
                            with archive_content.extractfile(f'{name}-{version}/.cargo_vcs_info.json') as original:
                                vcs = json.load(original)
                            with archive_content.extractfile(f'{name}-{version}/Cargo.toml') as original:
                                original_manifest = tomllib.loads(original.read().decode())
                        if (vcs['git']['sha1'] != revision or vcs['path_in_vcs'] != supplement['path_in_vcs']
                                or original_manifest['package']['repository'] != repository):
                            raise ValueError('补充许可与锁定crate中的VCS记录不符')
                        for filename, expected_digest in supplement['files'].items():
                            if not re.fullmatch(r'[A-Za-z0-9_.-]+', filename) or filename in ('.', '..'):
                                raise ValueError('补充许可文件名非法')
                            cache = ROOT / '.env/license-supplements' / (name + '-' + version) / revision / filename
                            url = repository.replace('https://github.com/', 'https://raw.githubusercontent.com/') + '/' + revision + '/' + filename
                            if not cache.is_file() and args.fetch_missing_notices:
                                with urlopen(url, timeout=30) as response:
                                    data = response.read((1 << 20) + 1)
                                if len(data) > 1 << 20 or hashlib.sha256(data).hexdigest() != expected_digest:
                                    raise ValueError('下载的补充许可超过上限或摘要不符')
                                cache.parent.mkdir(parents=True, exist_ok=True)
                                with cache.open('xb') as stream:
                                    stream.write(data)
                            if not cache.is_file() or sha(cache) != expected_digest:
                                raise ValueError('补充许可未缓存或摘要不符；可显式允许固定来源下载')
                            copied = destination / 'cargo' / (name + '-' + version) / filename
                            copied.parent.mkdir(parents=True, exist_ok=True)
                            copied.write_bytes(cache.read_bytes())
                            files.append({'path': str(copied.relative_to(destination)), 'sha256': expected_digest,
                                          'upstream_url': url, 'git_revision': revision,
                                          'crate_vcs_record_verified': True, 'verified_against_pinned_git': True})
                    except (OSError, ValueError, KeyError) as failure:
                        issues.append('补充许可校验失败: ' + str(failure))
                if not files:
                    issues.append('未找到分发的许可证正文')
            packages.append({'name': name, 'version': version, 'workspace': local,
                             'source': package['source'], 'license_declared': declared,
                             'license_concluded': 'NOASSERTION', 'archive_sha256': archive_sha256,
                             'license_files': files, 'issues': issues, 'passed': not issues})
            if numeric:
                packages[-1]['patched_origin'] = numeric
                packages[-1]['archive_sha256'] = None
            # 保留旧Cargo声明原文，仅在SPDX输出中规范两个已知旧式OR拼写。
            expression = {'MIT/Apache-2.0': 'MIT OR Apache-2.0',
                          'Apache-2.0/MIT': 'Apache-2.0 OR MIT'}.get(declared, declared)
            spdx_package = {'SPDXID': ids[package['id']], 'name': name, 'versionInfo': version,
                            'downloadLocation': 'NOASSERTION', 'filesAnalyzed': False,
                            'licenseDeclared': expression or 'NOASSERTION',
                            'licenseConcluded': 'NOASSERTION', 'copyrightText': 'NOASSERTION',
                            'externalRefs': [{'referenceCategory': 'PACKAGE-MANAGER',
                                              'referenceType': 'purl',
                                              'referenceLocator': f'pkg:cargo/{name}@{quote(version, safe="")}'}]}
            if numeric:
                spdx_package['sourceInfo'] = ('Patched from crates.io SHA256 ' + numeric['original_registry']
                                              + ' with patch SHA256 ' + numeric['patch_sha256'])
            elif archive_sha256:
                spdx_package['checksums'] = [{'algorithm': 'SHA256', 'checksumValue': archive_sha256}]
            spdx_packages.append(spdx_package)
            relationships.append({'spdxElementId': 'SPDXRef-DOCUMENT', 'relationshipType': 'DESCRIBES',
                                  'relatedSpdxElement': ids[package['id']]})
        for node in metadata['resolve']['nodes']:
            for dependency in node['deps']:
                relationships.append({'spdxElementId': ids[node['id']], 'relationshipType': 'DEPENDS_ON',
                                      'relatedSpdxElement': ids[dependency['pkg']]})

    baseline = json.loads((ROOT / 'compat/java-baseline.json').read_text())
    icu = ROOT / '.runtime/upstream-dependencies/com/ibm/icu/icu4j/74.2/icu4j-74.2.jar'
    icu_sha256 = sha(icu)
    expected_icu = baseline['dependencies'].get(str(icu.relative_to(ROOT)))
    with zipfile.ZipFile(icu) as archive:
        license_bytes = archive.read('LICENSE')
    (destination / 'LICENSE-ICU4J-74.2.txt').write_bytes(license_bytes)
    generator = ROOT / 'tools/UnicodeDataGenerator.java'
    generated = temporary / 'unicode-15.1.bin'
    compile_result = run(['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', str(icu),
                          '-d', str(temporary), str(generator)])
    if compile_result['exit_code'] == 0:
        run(['java', '-cp', str(temporary) + ':' + str(icu), 'UnicodeDataGenerator', str(generated)])
    unicode = {'generator_sha256': sha(generator), 'icu4j_version': '74.2', 'unicode_version': '15.1',
               'icu4j_sha256': icu_sha256, 'expected_icu4j_sha256': expected_icu,
               'license_sha256': hashlib.sha256(license_bytes).hexdigest(),
               'runtime_table_sha256': sha(ROOT / 'crates/scheme/src/unicode-15.1.bin'),
               'regenerated_table_sha256': sha(generated) if generated.is_file() else None}
    unicode['passed'] = (expected_icu == icu_sha256
                         and unicode['runtime_table_sha256'] == unicode['regenerated_table_sha256'])
    now = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
    lock_sha256 = sha(lock_path)
    manifest_value = {'schema_version': 1, 'generated_at': now, 'cargo_lock_sha256': lock_sha256,
                      'packages': packages, 'unicode': unicode, 'bundled_sources': bundled_sources,
                      'scope': 'Cargo.lock的完整解析图，包含开发、构建及平台专属包；不是每个目标二进制实际链接包的声明。许可证正文按缓存归档校验，license_concluded不作法律裁定。'}
    save(destination / 'inventory.json', manifest_value)
    save(destination / 'sbom.spdx.json', {
        'spdxVersion': 'SPDX-2.3', 'dataLicense': 'CC0-1.0', 'SPDXID': 'SPDXRef-DOCUMENT',
        'name': 'parrot-scheme-' + args.manifest + '-locked-cargo-graph',
        'documentNamespace': f'https://parrot-scheme.invalid/spdx/{args.id}/{lock_sha256}',
        'creationInfo': {'creators': ['Tool: parrot-scheme-rust-license-inventory'], 'created': now},
        'documentComment': manifest_value['scope'], 'packages': spdx_packages, 'relationships': relationships,
    })
    unchanged = (before == source_digests()
                 and all(sha(ROOT / path) == value for path, value in inputs.items()))
    if parrot_candidate:
        unchanged = unchanged and validate(candidate_path) == parrot_candidate
        for name, source in [('PARROT-LICENSE-POLICY.json', ROOT / 'compat/parrot-license-policy.json'),
                             ('PARROT-LICENSE-CANDIDATE.json', candidate_path),
                             ('PARROT-LICENSE.patch', ROOT / parrot_candidate['patch'])]:
            shutil.copy2(source, destination / name)
    success = (metadata is not None and len(packages) == len(metadata['packages'])
               and all(package['passed'] for package in packages)
               and all(item['passed'] for item in root_licenses) and unicode['passed']
               and all(item['passed'] for item in bundled_sources)
               and all(step['exit_code'] == 0 for step in steps) and unchanged)
    report = {'schema_version': 1, 'success': success,
              'tests': len(packages) + len(root_licenses) + 1 + sum(len(item['files']) + 1 for item in bundled_sources),
              'package_count': len(packages), 'packages_with_notices': sum(bool(p['license_files']) for p in packages),
              'issues': [{'name': p['name'], 'issues': p['issues']} for p in packages if p['issues']],
              'root_licenses': root_licenses, 'unicode': unicode, 'steps': steps,
              'bundled_sources': bundled_sources,
              'execution': context(), 'source_unchanged': unchanged, 'source_digests': before,
              'manifest': str(manifest_path.relative_to(ROOT)), 'input_digests': inputs,
              'parrot_archive_sha256': parrot_archive_sha,
              'parrot_license_candidate': ({'report': str(candidate_path.relative_to(ROOT)),
                                           'sha256': sha(candidate_path),
                                           'patch_sha256': parrot_candidate['patch_sha256'],
                                           'policy_sha256': parrot_candidate['policy_sha256']}
                                          if parrot_candidate else None),
              'output_directory': str(destination.relative_to(ROOT)),
              'artifacts': {str(path.relative_to(ROOT)): sha(path)
                            for path in sorted(destination.rglob('*')) if path.is_file()},
              'scope': '指定manifest锁定Cargo图每包归档摘要和许可证原文完整性、四份项目许可材料及Unicode再生成来源核对。派生数值来源逐文件固定摘要并核对许可通知。Parrot路径依赖逐文件核对固定Git归档或显式独立许可候选；候选包含用户决定、八文件差异和补丁重放身份，原冻结来源保持。缺少许可证声明或正文仍判失败。包含开发和平台依赖，不证明实际链接、法律兼容或最终发布。'}
    save(target, report)
    print(json.dumps({key: report[key] for key in ['success', 'package_count', 'packages_with_notices', 'issues']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
