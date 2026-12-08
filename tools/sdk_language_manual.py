"""从选定的 JVM 语言快照为源码 SDK 组装离线 R6RS 手册与可运行程序。"""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from current_jvm import extract_current


MANUAL = Path('docs/R6RS-LANGUAGE-REFERENCE.md')
VERSION_LIBS = ['--library', 'docs/examples/library-versions/v12.sls',
                '--library', 'docs/examples/library-versions/v20.sls']
VERSION_MAIN = 'docs/examples/library-versions/main.sps'
PORT_MAIN = 'docs/examples/port-read/counts.sps'


def install(kit):
    with tempfile.TemporaryDirectory(dir=kit.parent) as temp:
        source, snapshot = extract_current(temp)
        paths = [source / MANUAL]
        for pattern in ('docs/reference/r6rs-errata.html', 'docs/reference/*.md', 'docs/reference/*.json', 'docs/examples/**/*.sps',
                        'docs/examples/**/*.sls', 'testkit/r6rs/**/*.ss', 'testkit/r6rs/**/*.json'):
            paths.extend(source.glob(pattern))
        for path in paths:
            relative = path.relative_to(source)
            if hashlib.sha256(path.read_bytes()).hexdigest() != snapshot['files'][relative.as_posix()]:
                raise ValueError(f'手册来源摘要不同 {relative}')
            dest = kit / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest)
        path = kit / MANUAL
        guide = path.read_text()
        # 两个已审查版本的多库命令分别从发行 CLI 和源码启动器运行。
        # 在 Rust 源码包中从包根运行同一个 Scheme 程序。
        example = ' '.join([*VERSION_LIBS, VERSION_MAIN])
        guide, count = re.subn(r'^(?:java -jar cli\.jar|\./bin/parrot-scheme) ' + re.escape(example) + '$',
                               './target/release/parrot-scheme-rust ' + example, guide, flags=re.M)
        if count != 1:
            raise ValueError('上游手册的多库示例入口已变化')
        guide = re.sub(r'^在解压后的(?:运行包| SDK )根目录执行以下命令。.*?三行结果依次为',
                       '在 SDK 根目录按默认目标目录构建 release CLI 后运行。三行结果依次为',
                       guide, flags=re.M)
        guide = guide.replace('(../examples/README.md)', '(../README.md#运行共享-scheme-示例)')
        heading, _, body = guide.partition('\n')
        path.write_text(f'{heading}\n\n本手册随 Rust 源码 SDK 交付。语言参考来自 JVM 快照 '
                        f'`{snapshot["base_commit"][:12]}`。命令使用 Rust CLI。'
                        'Rust 的宿主接口、换行设置与资源配额见 [SDK 使用说明](../README.md)。\n' + body)


def verify(kit, cli):
    # 只检查随包的文档引用。标准原文的外部链接可在联网时打开。
    links = set()
    for doc in [kit / MANUAL, *sorted((kit / 'docs/reference').glob('*.md'))]:
        for target in re.findall(r'\]\(([^)]+)\)', doc.read_text()):
            if target.startswith(('https://', 'http://', '#')):
                continue
            path = (doc.parent / target.split('#')[0]).resolve()
            path.relative_to(kit.resolve())
            if not path.exists():
                raise ValueError(f'离线链接缺少目标文件 {doc.name} {target}')
            links.add(path.relative_to(kit.resolve()).as_posix())
    runs = []
    for args, output in [
            ([*VERSION_LIBS, VERSION_MAIN], '((2 0) (2 0))\n(1 2 3)\nrejected\n'),
            ([PORT_MAIN], '(#vu8(1 2 3) #t)\n((65 128512) #t)\n#t\n#t\n')]:
        proc = subprocess.run([cli.resolve(), *args], cwd=kit, capture_output=True, timeout=120)
        if proc.returncode or proc.stderr or proc.stdout != output.encode():
            raise ValueError(f'手册示例执行失败 {args} {proc.stdout!r} {proc.stderr!r}')
        runs.append(dict(args=args, stdout=output))
    return dict(links=sorted(links), examples=runs)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('kit', type=Path)
    options = parser.parse_args()
    install(options.kit)
