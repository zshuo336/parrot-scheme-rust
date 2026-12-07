#!/usr/bin/env python3
"""用真实Cargo进程验证旧时间戳同步风险与内容同步修复；仅允许远端执行。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    args = parser.parse_args()
    destination = (ROOT / args.report).resolve()
    destination.relative_to(ROOT / 'docs/evidence')
    if destination.exists():
        raise SystemExit('拒绝覆盖原报告')
    commands, checks = [], []
    with tempfile.TemporaryDirectory(prefix='sync-cache-', dir=ROOT / '.env') as temporary:
        directory = Path(temporary)
        source, checkout = directory / 'source', directory / 'checkout'
        (source / 'src').mkdir(parents=True)
        checkout.mkdir()
        (source / 'Cargo.toml').write_text('[package]\nname="sync-cache-fixture"\nversion="0.0.0"\nedition="2021"\n[workspace]\n')
        code = source / 'src/main.rs'
        code.write_text('fn main() { println!("old"); }\n')
        old_time = 946684800
        os.utime(code, (old_time, old_time))

        def run(argv):
            result = subprocess.run(argv, cwd=checkout, text=True, capture_output=True, timeout=120)
            commands.append(dict(command=argv, exit_code=result.returncode,
                                 stdout=result.stdout, stderr=result.stderr))
            if result.returncode:
                raise RuntimeError(result.stderr)
            return result.stdout.strip()

        def check(name, expected, actual):
            checks.append(dict(name=name, expected=expected, actual=actual, passed=expected == actual))

        cargo = ['cargo', 'run', '--offline', '--quiet', '--target-dir', str(directory / 'target')]
        run(['rsync', '-a', str(source) + '/', str(checkout) + '/'])
        check('首次构建读取旧内容', 'old', run(cargo))
        code.write_text('fn main() { println!("new"); }\n')
        os.utime(code, (old_time + 2, old_time + 2))
        run(['rsync', '-a', str(source) + '/', str(checkout) + '/'])
        check('旧同步方式可复现陈旧产物', 'old', run(cargo))
        # 先让目的文件回到旧内容，再使用生产同步参数接收同长度新内容。
        (checkout / 'src/main.rs').write_text('fn main() { println!("old"); }\n')
        os.utime(checkout / 'src/main.rs', (old_time, old_time))
        fixed = ['rsync', '-a', '--checksum', '--no-times', str(source) + '/', str(checkout) + '/']
        run(fixed)
        check('修复同步触发真实Cargo重建', 'new', run(cargo))
        check('接收时间晚于旧来源', True, (checkout / 'src/main.rs').stat().st_mtime > old_time + 2)
        before = (checkout / 'src/main.rs').stat().st_mtime_ns
        run(fixed)
        check('相同内容不扰动接收时间', before, (checkout / 'src/main.rs').stat().st_mtime_ns)
        check('生产同步包含受验参数', True,
              'rsync -a --checksum --no-times --exclude target' in (ROOT / 'tools/remote.sh').read_text())
    report = dict(schema_version=1, execution=context(), tests=len(checks),
                  success=all(item['passed'] for item in checks), checks=checks, commands=commands,
                  sources={name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
                           for name in ['tools/remote.sh', 'tools/verify.py', 'tools/run_sync_cache_review.py']},
                  scope='独立微型crate复现mtime增量构建风险，校验生产rsync参数；不替代语言候选完整工程及差分。')
    destination.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'checks']}, ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
