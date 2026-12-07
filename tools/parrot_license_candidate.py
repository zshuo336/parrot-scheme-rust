#!/usr/bin/env python3
"""生成并校验Parrot独立许可补丁及可编译候选，冻结来源始终只读。"""
import argparse
import difflib
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def file_digests(directory):
    files = {}
    for path in sorted(directory.rglob('*')):
        if path.is_symlink():
            raise ValueError('许可候选不接受符号链接')
        if path.is_file():
            files[path.relative_to(directory).as_posix()] = digest(path)
    return files


def validate(candidate_path):
    candidate_path = candidate_path.resolve()
    candidate_path.relative_to(ROOT / '.env/parrot-licensed')
    candidate = json.loads(candidate_path.read_text())
    if not candidate.get('success'):
        raise ValueError('许可候选未通过生成校验')
    policy = ROOT / 'compat/parrot-license-policy.json'
    if digest(policy) != candidate['policy_sha256']:
        raise ValueError('许可决定摘要不符')
    source = ROOT / candidate['source_directory']
    if source.resolve() != candidate_path.parent / 'source':
        raise ValueError('许可候选来源不在独立目录')
    if file_digests(source) != candidate['effective_files']:
        raise ValueError('许可候选源码改变或包含额外文件')
    patch = ROOT / candidate['patch']
    if digest(patch) != candidate['patch_sha256']:
        raise ValueError('许可补丁摘要不符')
    baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
    frozen_root = ROOT / baseline['snapshot']
    frozen = json.loads(frozen_root.with_suffix('.json').read_text())
    if candidate['baseline'] != baseline or file_digests(frozen_root) != frozen['files']:
        raise ValueError('冻结Parrot来源或基线身份不符')
    decision = json.loads(policy.read_text())
    expected_files = {f'crates/{name}/{filename}' for name in decision['packages']
                      for filename in ['Cargo.toml', 'LICENSE-AGPL-3.0']}
    changed = {name for name in frozen['files'].keys() | candidate['effective_files'].keys()
               if frozen['files'].get(name) != candidate['effective_files'].get(name)}
    if changed != expected_files or decision['baseline_revision'] != baseline['revision']:
        raise ValueError('许可候选包含范围外的源码差异')
    expected_patch = []
    for name in decision['packages']:
        relative = f'crates/{name}/Cargo.toml'
        original = tomllib.loads((frozen_root / relative).read_text())
        effective = tomllib.loads((source / relative).read_text())
        expected = dict(original)
        expected['package'] = dict(original['package'], license=decision['license'])
        if effective != expected:
            raise ValueError('许可候选修改非许可字段')
        notice = f'crates/{name}/LICENSE-AGPL-3.0'
        if digest(source / notice) != decision['license_sha256']:
            raise ValueError('许可候选全文与固定来源不符')
        expected_patch.extend(difflib.unified_diff(
            (frozen_root / relative).read_text().splitlines(True),
            (source / relative).read_text().splitlines(True),
            fromfile='a/' + relative, tofile='b/' + relative))
        expected_patch.extend(difflib.unified_diff(
            [], (source / notice).read_text().splitlines(True),
            fromfile='/dev/null', tofile='b/' + notice))
    if patch.read_text() != ''.join(expected_patch):
        raise ValueError('许可补丁与候选的实际差异不符')
    return candidate


def licensed_manifest(candidate, destination):
    """复制适配器源码后仅重定向路径；原适配器清单和冻结来源不写入。"""
    destination.mkdir(parents=True, exist_ok=False)
    source = ROOT / 'adapters/parrot'
    for name in ['src', 'tests', 'Cargo.lock']:
        original = source / name
        if original.is_dir():
            shutil.copytree(original, destination / name)
        elif original.is_file():
            shutil.copy2(original, destination / name)
    manifest = source / 'Cargo.toml'
    text = manifest.read_text()
    text = text.replace('path = "../../crates/scheme"',
                        'path = "' + str(ROOT / 'crates/scheme') + '"')
    text = text.replace('path = "../../third_party/', 'path = "' + str(ROOT / 'third_party') + '/')
    old = '../../' + candidate['baseline']['snapshot']
    new = str(ROOT / candidate['source_directory'])
    if old not in text:
        raise ValueError('适配器路径与固定基线不符')
    text = text.replace(old, new)
    target = destination / 'Cargo.toml'
    target.write_text(text)
    return target


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端生成')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--id', required=True)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9_-]*', args.id):
        parser.error('候选编号非法')
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        parser.error('拒绝覆盖报告')
    policy_path = ROOT / 'compat/parrot-license-policy.json'
    policy = json.loads(policy_path.read_text())
    if (policy['license'] != 'AGPL-3.0-only' or set(policy['packages']) != {
            'parrot', 'parrot-api', 'parrot-api-derive', 'parrot-config'}):
        raise ValueError('许可策略范围不符')
    baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
    if baseline['revision'] != policy['baseline_revision']:
        raise ValueError('许可策略和冻结基线不符')
    frozen = ROOT / baseline['snapshot']
    original = json.loads(frozen.with_suffix('.json').read_text())
    if file_digests(frozen) != original['files']:
        raise ValueError('冻结来源已改变')
    license_path = ROOT / policy['license_cache']
    if digest(license_path) != policy['license_sha256']:
        raise ValueError('许可全文摘要不符')
    work = ROOT / '.env/parrot-licensed' / args.id
    work.mkdir(parents=True, exist_ok=False)
    source = work / 'source'
    shutil.copytree(frozen, source)
    changes, diffs = [], []
    for package in policy['packages']:
        relative = f'crates/{package}/Cargo.toml'
        path = source / relative
        before = path.read_text()
        manifest = tomllib.loads(before)
        if manifest['package']['name'] != package:
            raise ValueError('包身份不符')
        original_license = manifest['package'].get('license')
        # Locate the parsed package table; no dependency or workspace fields change.
        match = re.search(r'(?ms)^\[package\]\s*\n(.*?)(?=^\[|\Z)', before)
        if match is None or manifest['package'].get('license-file'):
            raise ValueError('不支持的包许可清单结构')
        block = match[1]
        declaration = 'license = "AGPL-3.0-only"\n'
        if original_license:
            block, replaced = re.subn(r'(?m)^license\s*=.*\n', declaration, block)
            if replaced != 1:
                raise ValueError('包许可字段不唯一')
        else:
            block += declaration
        after = before[:match.start(1)] + block + before[match.end(1):]
        expected = dict(manifest['package'], license='AGPL-3.0-only')
        parsed = tomllib.loads(after)
        if parsed['package'] != expected or {k: v for k, v in parsed.items() if k != 'package'} != {
                k: v for k, v in manifest.items() if k != 'package'}:
            raise ValueError('许可修改超出单一字段')
        path.write_text(after)
        diffs.extend(difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                         fromfile='a/' + relative, tofile='b/' + relative))
        license_relative = f'crates/{package}/LICENSE-AGPL-3.0'
        copied = source / license_relative
        if copied.exists():
            raise ValueError('拒绝覆盖已有许可正文')
        shutil.copy2(license_path, copied)
        diffs.extend(difflib.unified_diff([], copied.read_text().splitlines(True),
                                         fromfile='/dev/null', tofile='b/' + license_relative))
        changes.append({'package': package, 'original_license': original_license,
                        'candidate_license': policy['license'], 'manifest': relative,
                        'license_file': license_relative, 'license_sha256': digest(copied)})
    patch = ROOT / 'patches/parrot' / (args.id + '.patch')
    patch.parent.mkdir(parents=True, exist_ok=True)
    with patch.open('x') as stream:
        stream.write(''.join(diffs))
    effective = file_digests(source)
    differences = {name for name in original['files'].keys() | effective.keys()
                   if original['files'].get(name) != effective.get(name)}
    expected_changes = {item[key] for item in changes for key in ['manifest', 'license_file']}
    if differences != expected_changes:
        raise ValueError('候选差异超出八份许可文件')
    # Apply the deliverable independently and compare every byte, including additions.
    replay = work / 'patch-replay'
    shutil.copytree(frozen, replay)
    run = subprocess.run(['git', 'apply', '--no-index', str(patch)], cwd=replay,
                         text=True, capture_output=True, timeout=60)
    replay_ok = run.returncode == 0 and file_digests(replay) == effective
    unchanged = file_digests(frozen) == original['files']
    candidate = {'schema_version': 1, 'success': replay_ok and unchanged,
                 'tests': 7, 'passed': 4 + int(differences == expected_changes) + int(replay_ok) + int(unchanged),
                 'baseline': baseline, 'source_directory': source.relative_to(ROOT).as_posix(),
                 'effective_files': effective, 'changes': changes,
                 'policy_sha256': digest(policy_path), 'patch': patch.relative_to(ROOT).as_posix(),
                 'patch_sha256': digest(patch), 'patch_replay': {'exit_code': run.returncode,
                     'stdout': run.stdout, 'stderr': run.stderr, 'identical': replay_ok},
                 'frozen_source_unchanged': unchanged, 'execution': context(),
                 'scope': policy['scope'] + '仅八文件许可差异及独立补丁逐字节重放；实际依赖许可清单和编译集成另验收。'}
    candidate_path = work / 'candidate.json'
    candidate_path.write_text(json.dumps(candidate, ensure_ascii=False, indent=2) + '\n')
    with report.open('x') as stream:
        json.dump(candidate, stream, ensure_ascii=False, indent=2)
    print(json.dumps({'success': candidate['success'], 'tests': candidate['tests'],
                      'candidate': candidate_path.relative_to(ROOT).as_posix(),
                      'patch_sha256': candidate['patch_sha256']}), flush=True)
    return 0 if candidate['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
