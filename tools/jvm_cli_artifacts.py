"""核对独立 JVM 构建生成的 CLI 及其运行依赖。"""
import hashlib
import json
import os
import subprocess
from pathlib import Path

from current_jvm import current_manifest, math_recipe_path, reference_inputs


def review_receipt(root, manifest, flavor):
    directory = root / 'docs/evidence'
    prefix = manifest.parent.name + '-' + flavor
    selection = manifest.with_name('accepted-reviews.json')
    if not selection.exists():
        return directory / (prefix + '.json')
    selections = json.loads(selection.read_bytes())
    if flavor not in selections:
        return directory / (prefix + '.json')
    entry = selections[flavor]
    name = entry['name']
    if Path(name).name != name or not name.startswith(prefix + '-') or not name.endswith('.json'):
        raise ValueError('选定的 JUnit 复验报告与快照或构建类型不符')
    path = directory / name
    if hashlib.sha256(path.read_bytes()).hexdigest() != entry['sha256']:
        raise ValueError('选定的 JUnit 复验报告摘要不符')
    return path


def current_cli(root, receipt=None):
    manifest = current_manifest()
    raw = manifest.read_bytes()
    snapshot = json.loads(raw)
    directory = root / 'docs/evidence'
    receipt = receipt or review_receipt(root, manifest, 'reference')
    receipt = Path(receipt).resolve()
    if receipt.parent != directory.resolve():
        raise ValueError('JVM JUnit 报告必须位于项目证据目录')
    review = json.loads(receipt.read_bytes())
    expected = {name: snapshot[name] for name in ('base_commit', 'archive_sha256')}
    expected['manifest_sha256'] = hashlib.sha256(raw).hexdigest()
    if review.get('working_snapshot') != expected:
        raise ValueError('JVM JUnit 制品与当前上游快照不一致')
    files = dict(snapshot['files'])
    correction = review.get('current_reference_correction')
    if correction is None:
        if receipt != review_receipt(root, manifest, 'original').resolve():
            raise ValueError('JVM 参考报告缺少当前修正清单')
    else:
        recipe = json.loads(math_recipe_path().read_bytes())
        if correction != recipe:
            raise ValueError('JVM 参考报告与当前修正清单不符')
        _, files = reference_inputs(root, recipe, files)
    if files != review['source_before'] or files != review['source_after']:
        raise ValueError('JVM 编译输入与当前工作区快照不一致')
    jar = root / '.env/jvm-review' / receipt.stem / 'scheme-cli.jar'
    artifacts = reviewed_artifacts(root, jar, review)
    return snapshot, receipt, jar, artifacts


def fingerprints(root, paths):
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}


def current_cli_identity(root):
    """固定独立 CLI 对照使用的工作区、JUnit 原件、JAR 和依赖。"""
    snapshot, receipt, jar, artifacts = current_cli(root)
    return {
        'upstream': snapshot['upstream'],
        'revision': snapshot['base_commit'],
        'archive_sha256': snapshot['archive_sha256'],
        'java_reference_report': str(receipt.relative_to(root)),
        'java_reference_report_sha256': hashlib.sha256(receipt.read_bytes()).hexdigest(),
        'java_jar': str(jar.relative_to(root)),
        'java_jar_sha256': artifacts[str(jar.relative_to(root))],
        'cli_artifacts': artifacts,
    }


def probe_classpath(root, identity):
    """宿主探针使用 JUnit 制包时验证的 JAR 与同一组依赖。"""
    return os.pathsep.join(str(root / name) for name in identity['cli_artifacts'])


def build_current_probe(root, work, identity):
    """用当前 JUnit 已核验的类路径构建独立 Scheme 求值探针。"""
    classes = work / 'java-probe'
    classes.mkdir()
    source = root / 'tools/JavaProbe.java'
    classpath = probe_classpath(root, identity)
    command = [str(root / '.env/jdk/bin/javac'), '--release', '11', '-encoding', 'UTF-8',
               '-cp', classpath, '-d', str(classes), str(source)]
    subprocess.run(command, check=True)
    build = {'command': command, 'source_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
             'class_sha256': hashlib.sha256((classes / 'JavaProbe.class').read_bytes()).hexdigest()}
    return os.pathsep.join((str(classes), classpath)), build


def reviewed_artifacts(root, jar, review, *, required=True):
    steps = review['steps']
    if not review['success'] or not review['source_unchanged'] or not any(
            s['exit_code'] == 0 and '-Dcli.jar=' + str(jar) in s['command'] for s in steps):
        raise ValueError('JUnit 成功报告与参考 JAR 路径不符')
    if 'cli_artifacts' not in review:
        if required:
            raise ValueError('JUnit 报告缺少参考 JAR 及运行依赖摘要')
        return None
    # 主源码 javac 的类路径就是制包时写入 JAR 清单的有序依赖列表。
    command = steps[0]['command']
    if command[0] != 'javac' or '-cp' not in command:
        raise ValueError('缺少 JVM 主源码编译命令')
    deps = [Path(s) for s in command[command.index('-cp') + 1].split(os.pathsep) if s]
    observed = fingerprints(root, [jar, *deps])
    if not review.get('cli_artifacts_unchanged') or observed != review['cli_artifacts']:
        raise ValueError('参考 JAR 或运行依赖与 JUnit 执行时不同')
    return observed
