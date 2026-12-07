#!/usr/bin/env python3
"""仅在指定远端隔离前缀验证真实CLI打包、升级、回滚及损坏恢复。"""
import argparse
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import time
import traceback
from unittest.mock import patch

from build_release import build
from evidence_context import context
import install_release as installer
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(condition, reason):
    if not condition:
        raise AssertionError(reason)


def rejected(operation):
    try:
        operation()
    except (ValueError, OSError, tarfile.TarError):
        return
    raise AssertionError('非法输入未被拒绝')


def license_materials(receipt, sources):
    receipt = receipt.resolve()
    receipt.relative_to(ROOT / 'docs/progress/evidence')
    require(not receipt.is_symlink() and receipt.name == 'raw.json', '需要固定许可批次的raw.json')
    report = json.loads(receipt.read_text())
    require(report.get('success') is True and report.get('source_unchanged') is True
            and report.get('manifest') == 'Cargo.toml', '许可报告未通过或不是语言依赖图')
    require(report.get('source_digests') == sources, '许可报告不属于当前源码候选')
    for name, expected in report.get('input_digests', {}).items():
        path = (ROOT / name).resolve()
        path.relative_to(ROOT)
        require(sha(path) == expected, '许可输入已改变: ' + name)
    directory = (ROOT / report['output_directory']).resolve()
    directory.relative_to(ROOT / 'docs/licenses')
    require(directory.is_dir() and not directory.is_symlink(), '许可材料目录缺失或为链接')
    paths = list(directory.rglob('*'))
    require(not any(path.is_symlink() for path in paths), '许可材料包含链接')
    actual = {str(path.relative_to(ROOT)): sha(path) for path in paths if path.is_file()}
    require(actual and actual == report.get('artifacts'), '许可文件集合或摘要与固定报告不同')
    inventory = json.loads((directory / 'inventory.json').read_text())
    packages = inventory['packages']
    require(inventory['cargo_lock_sha256'] == sha(ROOT / 'Cargo.lock'), '许可清单锁文件不符')
    require(len(packages) == report.get('package_count') == report.get('packages_with_notices')
            and all(not item['issues'] for item in packages), '许可包数或材料完整性不符')
    return directory, {'report': str(receipt.relative_to(ROOT)), 'sha256': sha(receipt),
                       'directory': str(directory.relative_to(ROOT)),
                       'packages': len(packages), 'artifacts': actual}


def verified_build_inputs(receipt, checkpoint, sources):
    receipt = receipt.resolve(strict=True)
    receipt.relative_to(ROOT / 'docs/progress/evidence')
    checkpoint = checkpoint.resolve(strict=True)
    checkpoint.relative_to(ROOT / 'docs/progress/checkpoints')
    require(receipt.name == 'raw.json', '需要已固定的双构建原件')
    manifest_path = checkpoint / 'manifest.json'
    manifest = json.loads(manifest_path.read_bytes())
    index = receipt.with_name('report.json')
    index_hash = sha(index)
    require(any(row['id'] == receipt.parent.name and row['passed'] and row['report_sha256'] == index_hash
                for row in manifest['evidence']), '保存点没有绑定此构建报告')
    for name in ('docs/TASKS.md', 'docs/EXECUTION-PLAN.md'):
        require(sha(checkpoint / name) == manifest['files'][name], '保存点的任务或计划已改变')
    summary = json.loads(index.read_bytes())
    require(summary['passed'] and summary['source_sha256'] == sha(receipt), '双构建报告摘要不符')
    report = json.loads(receipt.read_bytes())
    require(report['success'] and report['source_unchanged'] and report['source_digests'] == sources,
            '双构建来源不属于当前源码候选')
    steps = report['steps']
    require(len(steps) == 4 and all(step['exit_code'] == 0 for step in steps), '两个构建和执行均须成功')
    cli, = [row for row in report['comparisons'] if row['artifact'] == 'parrot-scheme-rust']
    require(cli['passed'] and len(cli['sha256']) == 2 and len(set(cli['sha256'])) == 1, '双构建 CLI 摘要不同')
    binaries = []
    for build_step, probe in zip(steps[:2], steps[2:]):
        cmd = build_step['command']
        target = Path(cmd[cmd.index('--target-dir') + 1]).resolve(strict=True)
        target.relative_to(ROOT / '.env/reproducible')
        binary = (target / 'release/parrot-scheme-rust').resolve(strict=True)
        require(binary.parent.parent == target and probe['command'][0] == str(binary)
                and probe['stdout'] == '42\n' and not probe['stderr'], '构建目录与实际执行文件不一致')
        require(sha(binary) == cli['sha256'][0], '磁盘上的 CLI 与双构建报告不符')
        binaries.append(binary)
    require(not binaries[0].samefile(binaries[1]), '需要来自两个构建目录的独立文件')
    return binaries, {'build_report': str(receipt.relative_to(ROOT)), 'build_report_sha256': sha(receipt),
                      'checkpoint': checkpoint.name, 'checkpoint_manifest_sha256': sha(manifest_path),
                      'cli_sha256': cli['sha256'][0]}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--id', required=True)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--old-binary', required=True, type=Path)
    parser.add_argument('--old-binary-sha256', required=True)
    parser.add_argument('--old-release-report', type=Path, help='使用旧 CLI 已验收的安装报告逐字对照回滚行为')
    parser.add_argument('--license-report', required=True, type=Path)
    parser.add_argument('--reproducible-report', type=Path, help='使用已登记的两个独立构建产物打包')
    parser.add_argument('--checkpoint', type=Path, help='将不可变任务保存点的摘要写入候选来源')
    args = parser.parse_args()
    if bool(args.reproducible_report) != bool(args.checkpoint):
        parser.error('制品复验需要同时指定构建报告和保存点')
    if not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9_-]*', args.id):
        parser.error('验收编号非法')
    if not re.fullmatch(r'[0-9a-f]{64}', args.old_binary_sha256):
        parser.error('旧夹具需要显式SHA256')
    report_path = (ROOT / args.report).resolve()
    report_path.relative_to(ROOT / 'docs/evidence')
    if report_path.exists():
        parser.error('拒绝覆盖报告')
    directory = ROOT / '.env/release-install' / args.id
    directory.mkdir(parents=True, exist_ok=False)
    sources = source_digests()
    licenses, license_receipt = license_materials(ROOT / args.license_report, sources)
    old = args.old_binary.resolve()
    old.relative_to(ROOT / '.env')
    require(sha(old) == args.old_binary_sha256, '旧CLI夹具摘要不符')
    old_observation = None
    old_report_sha = None
    if args.old_release_report:
        receipt = args.old_release_report.resolve(strict=True)
        receipt.relative_to(ROOT/'docs/progress/evidence')
        index = json.loads(receipt.with_name('report.json').read_bytes())
        old_report_sha = sha(receipt)
        require(receipt.name == 'raw.json' and index['passed'] and index['source_sha256'] == old_report_sha,
                '旧版本安装报告未通过或摘要不符')
        prior = json.loads(receipt.read_bytes())
        require(prior['success'] and prior['source_unchanged'] and prior['artifacts'][1]['binary_sha256'] == args.old_binary_sha256,
                '旧安装报告与回滚用的二进制摘要不符')
        observed, = [case['detail'] for case in prior['cases'] if case['passed'] and case['name'] == '升级后实际执行新候选']
        require(observed['sha256'] == args.old_binary_sha256, '旧版本观察的实际程序摘要不符')
        old_observation = (observed['cycle_exit_code'], observed['stdout'], observed['stderr'])
    tools = {name: sha(ROOT / 'tools' / name) for name in
             ['build_release.py', 'install_release.py', 'run_release_install_review.py']}
    binding = {}
    version = args.id if args.reproducible_report else 'candidate-fixture'
    if args.reproducible_report:
        binaries, binding = verified_build_inputs(args.reproducible_report, args.checkpoint, sources)
        candidate, second = binaries
        build_step = {'source': binding['build_report'], 'exit_code': 0}
    else:
        command = ['cargo', 'build', '--offline', '--locked', '--release', '--workspace',
                   '--target-dir', str(directory / 'target')]
        run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=900)
        build_step = {'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr}
        candidate = second = directory / 'target/release/parrot-scheme-rust'
    cases, products = [], []

    def check(name, operation):
        started = time.monotonic()
        try:
            detail = operation()
            cases.append({'name': name, 'passed': True, 'detail': detail})
        except Exception:
            cases.append({'name': name, 'passed': False, 'traceback': traceback.format_exc()})
        cases[-1]['elapsed_seconds'] = time.monotonic() - started
        print(f'{name}: {cases[-1]["passed"]}', flush=True)

    if build_step['exit_code'] == 0:
        provenance = directory / 'provenance.json'
        provenance.write_text(json.dumps({'source_digests': sources, 'tool_digests': tools,
                                          'candidate_binary_sha256': sha(candidate),
                                          'old_fixture_binary_sha256': sha(old),
                                          'license_receipt': license_receipt, **binding,
                                          'scope': '隔离验收夹具；不是正式发布或受信签名。'}, sort_keys=True) + '\n')
        previous, current, repeat = [directory / name for name in ['previous.tar.gz', 'candidate.tar.gz', 'repeat.tar.gz']]
        prefix = directory / 'prefix'
        outside = directory / 'external-working-directory'
        outside.mkdir()

        def package():
            for binary, package_id, destination in [(old, 'previous-fixture', previous),
                                                     (candidate, version, current),
                                                     (second, version, repeat)]:
                manifest = build(binary, licenses, provenance, package_id, destination)
                installer.read_archive(destination)
                packaged = manifest['files']['bin/parrot-scheme-rust']['sha256']
                require(packaged == sha(binary), '打包的 CLI 已改变')
                if destination != previous and binding:
                    require(packaged == binding['cli_sha256'], '打包的 CLI 与双构建报告不符')
                products.append({'path': str(destination.relative_to(ROOT)), 'sha256': sha(destination),
                                 'files': len(manifest['files']), 'binary_sha256': sha(binary)})
            require(sha(current) == sha(repeat), '相同输入的制品摘要不同')
            require(sha(candidate) != sha(old), '新旧CLI夹具未区分')
            return products
        check('独立CLI打包与确定性归档', package)

        def active_binary(target_prefix=prefix):
            invocation = subprocess.run(['python3', str(ROOT / 'tools/install_release.py'), 'current',
                                         '--prefix', str(target_prefix)], cwd=outside,
                                        capture_output=True, text=True, timeout=30)
            require(invocation.returncode == 0, invocation.stderr)
            return Path(invocation.stdout.strip())

        def behavior(expected_old, target_prefix=prefix):
            binary = active_binary(target_prefix)
            expression = "(let ((x (cons 1 '()))) (set-cdr! x x) x)"
            invocation = subprocess.run([str(binary), '-e', expression], cwd=outside,
                                        capture_output=True, text=True, timeout=30)
            require(sha(binary) == (args.old_binary_sha256 if expected_old else sha(candidate)),
                    '激活的程序与预期版本摘要不符')
            if expected_old and old_observation is not None:
                observed = (invocation.returncode, invocation.stdout, invocation.stderr)
                require(observed == old_observation, repr(observed))
            elif expected_old:
                require(invocation.returncode == 0 and '#<cycle>' in invocation.stdout,
                        repr((invocation.returncode, invocation.stdout, invocation.stderr)))
            else:
                require(invocation.returncode != 0 and 'Cyclic datum has no external representation' in invocation.stderr,
                        repr((invocation.returncode, invocation.stdout, invocation.stderr)))
            simple = subprocess.run([str(binary), '-e', '(+ 40 2)'], cwd=outside,
                                    capture_output=True, text=True, timeout=30)
            require(simple.returncode == 0 and simple.stdout == '42\n' and not simple.stderr, repr(simple))
            return {'binary': str(binary.relative_to(ROOT)), 'sha256': sha(binary),
                    'cycle_exit_code': invocation.returncode, 'stdout': invocation.stdout, 'stderr': invocation.stderr}

        def first():
            state = installer.install(prefix, previous)
            require(state['current'] == 'previous-fixture' and state['previous'] is None, repr(state))
            rejected(lambda: installer.rollback(prefix))
            return behavior(True)
        check('首次安装与无历史回滚拒绝', first)

        def upgrade():
            state = installer.install(prefix, current)
            require(state['current'] == version and state['previous'] == 'previous-fixture', repr(state))
            return behavior(False)
        check('升级后实际执行新候选', upgrade)

        def idempotent():
            before = (prefix / 'active.json').read_bytes()
            installer.install(prefix, current)
            require((prefix / 'active.json').read_bytes() == before, '幂等安装修改历史')
        check('同制品重复安装幂等', idempotent)

        def rollback():
            state = installer.rollback(prefix)
            require(state['current'] == 'previous-fixture' and state['previous'] == version, repr(state))
            return behavior(True)
        check('回滚后实际执行旧夹具', rollback)
        check('再次回滚恢复新候选', lambda: (installer.rollback(prefix), behavior(False)))

        def conflict():
            artifact = directory / 'conflict.tar.gz'
            build(old, licenses, provenance, version, artifact)
            before = (prefix / 'active.json').read_bytes()
            rejected(lambda: installer.install(prefix, artifact))
            require((prefix / 'active.json').read_bytes() == before, '冲突改变活动状态')
        check('相同编号不同内容拒绝覆盖', conflict)

        def tampered_rollback():
            path = prefix / 'versions/previous-fixture/bin/parrot-scheme-rust'
            original = path.read_bytes()
            path.write_bytes(b'broken')
            before = (prefix / 'active.json').read_bytes()
            try:
                rejected(lambda: installer.rollback(prefix))
                require((prefix / 'active.json').read_bytes() == before, '损坏旧版仍切换状态')
            finally:
                path.write_bytes(original)
            return behavior(False)
        check('旧版本篡改后拒绝回滚', tampered_rollback)

        def tampered_mode():
            binary = prefix / 'versions' / version / 'bin/parrot-scheme-rust'
            binary.chmod(0o644)
            try:
                rejected(lambda: installer.validate_installed(binary.parents[1]))
            finally:
                binary.chmod(0o755)
        check('已安装执行权限篡改拒绝', tampered_mode)

        tiny = b'#!/bin/sh\nexit 0\n'
        manifest = {'schema_version': 1, 'release_id': 'tiny', 'executable': 'bin/tiny',
                    'files': {'bin/tiny': {'bytes': len(tiny), 'sha256': hashlib.sha256(tiny).hexdigest(), 'mode': 0o755}}}
        serial = 0

        def bad_archive(change=None, extra=None, raw_manifest=None, payload_name='bin/tiny'):
            nonlocal serial
            serial += 1
            artifact = directory / f'bad-{serial}.tar.gz'
            value = copy.deepcopy(manifest)
            if change:
                change(value)
            encoded = raw_manifest if raw_manifest is not None else json.dumps(value).encode()
            with tarfile.open(artifact, 'w:gz') as archive:
                for name, data in [('manifest.json', encoded), (payload_name, tiny)]:
                    member = tarfile.TarInfo(name)
                    member.size = len(data)
                    archive.addfile(member, io.BytesIO(data))
                if extra:
                    member, data = extra
                    archive.addfile(member, io.BytesIO(data) if data is not None else None)
            before = (prefix / 'active.json').read_bytes()
            rejected(lambda: installer.read_archive(artifact))
            rejected(lambda: installer.install(prefix, artifact))
            require((prefix / 'active.json').read_bytes() == before, '非法制品改变活动状态')

        for name, change in [
            ('摘要不符拒绝', lambda m: m['files']['bin/tiny'].update(sha256='0' * 64)),
            ('大小不符拒绝', lambda m: m['files']['bin/tiny'].update(bytes=0)),
            ('路径遍历拒绝', lambda m: m['files'].update({'../escaped': m['files'].pop('bin/tiny')})),
            ('绝对路径拒绝', lambda m: m['files'].update({'/tmp/escaped': m['files'].pop('bin/tiny')})),
            ('文件目录冲突拒绝', lambda m: m['files'].update({'bin': dict(m['files']['bin/tiny'])})),
            ('非执行入口拒绝', lambda m: m['files']['bin/tiny'].update(mode=0o644)),
            ('布尔清单版本拒绝', lambda m: m.update(schema_version=True)),
            ('负文件大小拒绝', lambda m: m['files']['bin/tiny'].update(bytes=-1)),
            ('超过总大小上限拒绝', lambda m: m['files']['bin/tiny'].update(bytes=installer.MAX_BYTES + 1)),
        ]:
            check(name, lambda change=change: bad_archive(change))
        duplicate = json.dumps(manifest).replace('"schema_version": 1', '"schema_version": 1, "schema_version": 1').encode()
        check('重复JSON字段拒绝', lambda: bad_archive(raw_manifest=duplicate))

        def reserved_manifest_parent():
            def change(value):
                value['files']['manifest.json/child'] = value['files'].pop('bin/tiny')
                value['executable'] = 'manifest.json/child'
            bad_archive(change, payload_name='manifest.json/child')
        check('清单保留路径作为父目录拒绝', reserved_manifest_parent)
        for name, kind, path in [('符号链接成员拒绝', tarfile.SYMTYPE, 'link'),
                                  ('硬链接成员拒绝', tarfile.LNKTYPE, 'hard'),
                                  ('重复归档成员拒绝', tarfile.REGTYPE, 'bin/tiny'),
                                  ('未登记归档成员拒绝', tarfile.REGTYPE, 'extra'),
                                  ('归档路径遍历拒绝', tarfile.REGTYPE, '../escaped')]:
            member = tarfile.TarInfo(path)
            member.type, member.linkname = kind, 'bin/tiny' if kind in (tarfile.SYMTYPE, tarfile.LNKTYPE) else ''
            check(name, lambda member=member: bad_archive(extra=(member, b'')))

        def ancestor_link():
            link = directory / 'ancestor'
            link.symlink_to(directory / 'prefix', target_is_directory=True)
            rejected(lambda: installer.install(link / 'nested', current))
            require(not (prefix / 'nested').exists(), '经符号链接创建了前缀')
        check('前缀祖先符号链接拒绝', ancestor_link)

        def stale_staging():
            target = directory / 'stale-staging'
            staging = target / 'versions/.staging-interrupted'
            staging.mkdir(parents=True)
            (staging / 'partial').write_bytes(b'partial interrupted payload')
            installer.install(target, current)
            require((staging / 'partial').read_bytes() == b'partial interrupted payload', '误删其他暂存目录')
            return behavior(False, target)
        check('残留未完成版本不影响新安装', stale_staging)

        def installed_link():
            path = prefix / 'versions/previous-fixture/provenance.json'
            original = path.read_bytes()
            path.unlink()
            path.symlink_to(provenance)
            try:
                rejected(lambda: installer.rollback(prefix))
            finally:
                path.unlink()
                path.write_bytes(original)
                path.chmod(0o644)
        check('已安装文件被链接替换后拒绝回滚', installed_link)

        def invalid_state():
            original = (prefix / 'active.json').read_bytes()
            try:
                for value in ['{}', '{"schema_version":1,"current":"candidate-fixture"}',
                              '{"schema_version":1,"current":null,"previous":null}',
                              '{"schema_version":1,"current":"../escape","previous":null}',
                              '{"schema_version":1,"current":"a","previous":"a"}']:
                    (prefix / 'active.json').write_text(value)
                    rejected(lambda: installer.state(prefix))
            finally:
                (prefix / 'active.json').write_bytes(original)
        check('损坏活动状态拒绝', invalid_state)

        def publication_failure():
            target = directory / 'failed-publication'
            installer.install(target, previous)
            before = (target / 'active.json').read_bytes()
            with patch.object(installer.os, 'replace', side_effect=OSError('injected replace failure')):
                rejected(lambda: installer.install(target, current))
            require((target / 'active.json').read_bytes() == before, '切换失败破坏旧状态')
            require(not list(target.glob('.active-*')), '遗留活动状态临时文件')
            installer.install(target, current)
            return behavior(False, target)
        check('活动状态替换失败后可重试恢复', publication_failure)

        def killed_before_publish():
            target = directory / 'killed-before-publish'
            installer.install(target, previous)
            code = ('import os,sys; from pathlib import Path; sys.path.insert(0,sys.argv[1]); '
                    'import install_release as i; i.publish=lambda *args:os._exit(91); '
                    'i.install(Path(sys.argv[2]),Path(sys.argv[3]))')
            child = subprocess.run(['python3', '-c', code, str(ROOT / 'tools'), str(target), str(current)], timeout=30)
            require(child.returncode == 91, repr(child))
            require(installer.state(target)['current'] == 'previous-fixture', '中止后旧状态丢失')
            behavior(True, target)
            installer.install(target, current)
            return behavior(False, target)
        check('版本落盘后进程中止仍可恢复升级', killed_before_publish)

        def concurrent_install():
            target = directory / 'concurrent'
            arguments = ['python3', str(ROOT / 'tools/install_release.py'), 'install',
                         '--prefix', str(target), '--archive', str(current)]
            children = [subprocess.Popen(arguments, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for _ in range(4)]
            outputs = []
            for child in children:
                stdout, stderr = child.communicate(timeout=60)
                outputs.append({'exit_code': child.returncode, 'stdout': stdout, 'stderr': stderr})
            require(all(item['exit_code'] == 0 for item in outputs), repr(outputs))
            require(installer.state(target)['previous'] is None, '并发重复安装破坏历史')
            return {'processes': outputs, 'behavior': behavior(False, target)}
        check('四进程并发安装串行化', concurrent_install)

    unchanged = (sources == source_digests() and all(sha(ROOT / 'tools' / name) == digest
                 for name, digest in tools.items())
                 and license_materials(ROOT / args.license_report, sources)[1] == license_receipt)
    if binding:
        unchanged = unchanged and (binaries, binding) == verified_build_inputs(
            args.reproducible_report, args.checkpoint, sources)
    success = build_step['exit_code'] == 0 and len(cases) == 32 and all(case['passed'] for case in cases) and unchanged
    report = {'schema_version': 1, 'success': success, 'tests': len(cases),
              'passed': sum(case['passed'] for case in cases), 'cases': cases, 'build': build_step,
              'artifacts': products, 'source_unchanged': unchanged, 'source_digests': sources,
              'tool_digests': tools, 'execution': context(),
              'license_receipt': license_receipt, 'build_binding': binding, 'old_release_report_sha256': old_report_sha,
              'scope': '指定远端隔离前缀中的真实CLI打包、确定性归档、升级回滚、完整性、权限、非法输入、并发和中止恢复；不证明物理掉电可靠性、受信签名、跨设备兼容或正式发布。'}
    report_path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'success': success, 'tests': len(cases), 'passed': report['passed']}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
