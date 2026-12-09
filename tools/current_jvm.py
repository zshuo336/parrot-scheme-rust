"""读取唯一的 JVM 上游，或在本地生成供远端复验的完整工作区快照。"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CONFIG = ROOT / 'compat/current-jvm-source.json'


def current_manifest():
    config = json.loads(CONFIG.read_bytes())
    manifest = ROOT / config['snapshot']
    manifest.resolve(strict=True).relative_to((ROOT / '.runtime').resolve())
    contents = manifest.read_bytes()
    if hashlib.sha256(contents).hexdigest() != config['manifest_sha256']:
        raise ValueError('当前 JVM 快照清单的摘要与配置不同')
    data = json.loads(contents)
    if data.get('upstream') != config['upstream'] or data.get('kind') != 'working-tree':
        raise ValueError('当前 JVM 快照与配置的上游目录不匹配')
    if data['archive_sha256'] != config['archive_sha256']:
        raise ValueError('当前 JVM 快照的归档摘要与选定版本不同')
    return manifest


def extract_current(parent):
    manifest = current_manifest()
    data = json.loads(manifest.read_bytes())
    archive = manifest.with_name('input.tar')
    if hashlib.sha256(archive.read_bytes()).hexdigest() != data['archive_sha256']:
        raise ValueError('当前 JVM 源码归档校验失败')
    dest = Path(tempfile.mkdtemp(prefix='current-jvm-', dir=parent))
    with tarfile.open(archive, 'r:') as tar:
        entries = tar.getmembers()
        if (len(entries) != len(data['files']) or {e.name for e in entries} != data['files'].keys()
                or any(not e.isreg() or e.mode != data['modes'][e.name] for e in entries)):
            raise ValueError('当前 JVM 源码归档成员与清单不符')
        tar.extractall(dest, members=entries, filter='data')
    return dest, data


def current_corpus_identity(report):
    manifest = json.loads(current_manifest().read_bytes())
    config = json.loads(CONFIG.read_bytes())
    expected = dict(upstream=manifest['upstream'], revision=manifest['base_commit'],
                    archive_sha256=manifest['archive_sha256'],
                    regression_corpus_sha256=config['regression_corpus_sha256'])
    corpus = ROOT / config['regression_corpus']
    if (report.get('corpus_reference') != expected or
            hashlib.sha256(corpus.read_bytes()).hexdigest() != expected['regression_corpus_sha256']):
        raise ValueError('目标交付使用的差分报告与当前 JVM 快照或共享语料不一致')
    return expected


def math_recipe_path():
    config = json.loads(CONFIG.read_bytes())
    name = config.get('reference_recipe') or config.get('math_recipe', 'compat/current-jvm-math.json')
    path = (ROOT / name).resolve(strict=True)
    path.relative_to((ROOT / 'compat').resolve())
    return path


def reference_inputs(root, recipe, manifest):
    """按应用顺序核对补丁原件并计算修正后的完整文件清单。旧批次使用单补丁。"""
    entries = recipe.get('patches', [recipe])
    if not entries:
        raise ValueError('JVM 修正清单缺少补丁')
    expected = dict(manifest)
    patches = []
    for entry in entries:
        patch = (root / entry['patch']).resolve(strict=True)
        patch.relative_to((root / 'patches/jvm').resolve())
        if hashlib.sha256(patch.read_bytes()).hexdigest() != entry['sha256']:
            raise ValueError('JVM 参考补丁摘要不符：' + patch.name)
        for name, (before, after) in entry['files'].items():
            if expected.get(name) != before:
                raise ValueError('JVM 修订前源码不符：' + name)
            expected[name] = after
        patches.append(patch)
    return patches, expected


def is_review_workspace(root):
    build_root = Path.home() / 'parrot/lang/scheme'
    return root == build_root or (
        root.parent == build_root / '.env' and Path.cwd() == root
        and os.environ.get('CARGO_TARGET_DIR') == str(root / 'target')
    )


def apply_math_reference(source, manifest):
    source = source.resolve(strict=True)
    if not is_review_workspace(ROOT) or not any(
            source.is_relative_to(ROOT / area) for area in ('.env/jvm-review', '.runtime/compat')):
        raise ValueError('JVM 参考补丁仅能应用于远端独立构建副本')
    recipe = json.loads(math_recipe_path().read_bytes())
    patches, expected = reference_inputs(ROOT, recipe, manifest)
    def tree_hashes():
        return {str(p.relative_to(source)): hashlib.sha256(p.read_bytes()).hexdigest()
                for p in source.rglob('*') if p.is_file()}
    if tree_hashes() != manifest:
        raise ValueError('JVM 补丁输入目录与原始快照不同')
    for patch in patches:
        subprocess.run(['patch', '--batch', '--fuzz=0', '--no-backup-if-mismatch',
                        '-p1', '-i', str(patch)], cwd=source, check=True)
    if tree_hashes() != expected:
        raise ValueError('应用 JVM 补丁后的源码与逐文件清单不符')
    return recipe, expected


def freeze(batch, output_dir=None):
    config = json.loads(CONFIG.read_bytes())
    upstream = (ROOT / config['upstream']).resolve(strict=True)
    def git(*args):
        return subprocess.check_output(['git', '--no-optional-locks', '-C', upstream, *args])
    if Path(git('rev-parse', '--show-toplevel').decode().strip()) != upstream:
        raise ValueError('指定目录必须是独立的 JVM Git 工作区根目录')
    def files():
        names = git('ls-files', '-z', '--cached', '--others', '--exclude-standard').split(b'\0')
        return sorted({n.decode() for n in names if n and (upstream / n.decode()).exists()})
    def status():
        return git('status', '--porcelain=v1', '--untracked-files=all').decode().splitlines()
    def mode(path):
        return 0o755 if path.stat().st_mode & 0o111 else 0o644
    if output_dir is None:
        output_dir = Path.home() / '.cache/parrot-scheme-rust/jvm-snapshots'
    output_dir = output_dir.expanduser().resolve()
    if not batch or Path(batch).name != batch or batch in {'.', '..'}:
        raise ValueError('请输入单个新批次目录名')
    if output_dir == upstream or upstream in output_dir.parents:
        raise ValueError('快照输出目录必须位于 JVM 工作区以外')
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / batch
    if destination.exists():
        raise FileExistsError(destination)
    revision = git('rev-parse', 'HEAD').decode().strip()
    names, changes = files(), status()
    hashes, modes = {}, {}
    with tempfile.TemporaryDirectory(dir=output_dir) as temp:
        stage = Path(temp) / 'snapshot'
        stage.mkdir()
        archive = stage / 'input.tar'
        with tarfile.open(archive, 'x') as tar:
            for name in names:
                path = upstream / name
                if path.resolve() != path or not path.is_file():
                    raise ValueError(f'快照成员不是普通文件: {name}')
                content = path.read_bytes()
                info = tarfile.TarInfo(name)
                info.mode = modes[name] = mode(path)
                info.size = len(content)
                tar.addfile(info, io.BytesIO(content))
                hashes[name] = hashlib.sha256(content).hexdigest()
        for name in names:
            path = upstream / name
            if hashes[name] != hashlib.sha256(path.read_bytes()).hexdigest() or modes[name] != mode(path):
                raise ValueError(f'冻结期间上游有变更: {name}')
        if files() != names or status() != changes or git('rev-parse', 'HEAD').decode().strip() != revision:
            raise ValueError('冻结期间上游工作区发生变化')
        data = dict(kind='working-tree', upstream=config['upstream'], base_commit=revision,
                    archive_sha256=hashlib.sha256(archive.read_bytes()).hexdigest(),
                    scope=['.'], status=changes, files=hashes, modes=modes)
        (stage / 'input.json').write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')
        stage.rename(destination)
    print(revision, len(names), data['archive_sha256'])
    return destination


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('batch', help='新的快照批次名')
    parser.add_argument('--output-dir', type=Path, help='快照批次的父目录，默认位于用户缓存目录')
    args = parser.parse_args()
    print(freeze(args.batch, args.output_dir))
