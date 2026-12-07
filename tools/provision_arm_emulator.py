#!/usr/bin/env python3
"""仅在远端.env中解包固定Ubuntu静态QEMU，不安装包或注册binfmt。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from urllib.request import urlopen

from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
FILENAME = 'qemu-user-static_8.2.2+ds-0ubuntu1.18_amd64.deb'
URL = 'https://archive.ubuntu.com/ubuntu/pool/universe/q/qemu/' + FILENAME
SHA256 = '5bb397f66063efa349f6fd5cb3b68cd96f29edd0994e4ba5115cf0859a716bf0'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        raise SystemExit('拒绝覆盖报告')
    archive = ROOT / '.env/downloads' / FILENAME
    archive.parent.mkdir(parents=True, exist_ok=True)
    destination = ROOT / '.env/qemu/8.2.2-ubuntu1.18'
    steps = []
    success = False
    try:
        if not archive.exists():
            temporary = archive.with_suffix('.download')
            with urlopen(URL, timeout=60) as source, temporary.open('wb') as output:
                while chunk := source.read(1 << 20):
                    output.write(chunk)
            if digest(temporary) != SHA256:
                raise ValueError('QEMU归档SHA256与固定APT元数据不一致')
            temporary.rename(archive)
        if digest(archive) != SHA256:
            raise ValueError('已缓存QEMU归档摘要不一致')
        destination.mkdir(parents=True, exist_ok=True)
        for command in [
            ['dpkg-deb', '--extract', str(archive), str(destination)],
            [str(destination / 'usr/bin/qemu-aarch64-static'), '--version'],
            [str(destination / 'usr/bin/qemu-aarch64-static'), '-cpu', 'help'],
        ]:
            result = subprocess.run(command, capture_output=True, text=True, timeout=120)
            steps.append({'command': command, 'exit_code': result.returncode,
                          'stdout': result.stdout, 'stderr': result.stderr})
            # QEMU 8.2 user-mode CPU help lists CPUs and intentionally exits 1.
            cpu_help = command[-2:] == ['-cpu', 'help']
            valid = (result.returncode in (0, 1) and 'Available CPUs:' in result.stdout
                     and 'cortex-a72' in result.stdout and not result.stderr) if cpu_help else result.returncode == 0
            if not valid:
                raise RuntimeError('QEMU解包或自检失败')
        success = 'cortex-a72' in steps[-1]['stdout']
    except Exception as error:
        steps.append({'error': repr(error)})
    data = {
        'schema_version': 1, 'success': success, 'tests': 3, 'steps': steps,
        'archive_url': URL, 'archive_sha256': digest(archive) if archive.exists() else None,
        'expected_sha256': SHA256, 'execution': context(),
        'extraction_root': str(destination),
        'binary_sha256': digest(destination / 'usr/bin/qemu-aarch64-static') if success else None,
        'scope': '固定摘要的Ubuntu静态QEMU仅解包到项目.env，显式调用ARM64用户态模拟器，不执行包维护脚本、不注册系统binfmt或修改系统软件。',
    }
    with report.open('x') as output:
        json.dump(data, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({'success': success, 'steps': steps}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
