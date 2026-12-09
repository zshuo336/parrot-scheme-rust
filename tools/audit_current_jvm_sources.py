"""核对当前 Git 归档中的实现文件、冻结审查记录、增量裁定及实际执行证据。"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import tarfile

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(test, reason):
    if not test:
        raise ValueError(reason)


def index(rows, field):
    result = {r[field]: r for r in rows}
    require(len(result) == len(rows), '重复的文件记录')
    return result


def audit(args):
    manifest_path = ROOT/'compat/jvm-current-file-review.json'
    manifest, junit, frozen, sdk, identity = (json.loads(p.read_bytes()) for p in
        (manifest_path,args.junit,args.frozen_review,args.sdk,args.identity))
    archive = ROOT/junit['upstream_archive']['archive']
    archive.resolve().relative_to(ROOT/'.env')
    require(junit['success'] and junit['source_unchanged'] and junit['source_before']==junit['source_after']
            and sha(archive)==junit['upstream_archive']['sha256'], '原版 JUnit 归档不一致')
    with tarfile.open(archive,'r:') as tree:
        require(tree.pax_headers.get('comment')==manifest['commit']==junit['upstream_archive']['commit'],
                'Git 归档提交不在审查版本内')
        current = {}
        for member in tree:
            name = member.name
            if '/src/main/java/' in name and name.endswith('.java'):
                require(name not in current and member.isfile(), '归档中的实现文件不唯一')
                current[name] = hashlib.sha256(tree.extractfile(member).read()).hexdigest()
    expected = {k:v for k,v in junit['source_after'].items() if '/src/main/java/' in k and k.endswith('.java')}
    require(current and current==expected, '归档与 JUnit 实现清单不同')
    require(frozen['success'] and frozen['all_files_have_review_records'] and frozen['frozen_source_unchanged']
            and not frozen['remaining_files'] and frozen['review_document_sha256']==sha(ROOT/'docs/JVM-FILE-REVIEW.md')
            and frozen['baseline_sha256']==sha(ROOT/'compat/java-baseline.json'), '冻结审查与文档摘要不符')
    prior = index(frozen['reviews'],'path')
    require(prior.keys()<=current.keys(), '有旧实现被删除，需要登记移除裁定')
    inherited = {k for k,v in prior.items() if v['record_valid'] and v['sha256']==current[k]}
    manual = index(manifest['reviews'],'file')
    excluded = set(manifest['device_only'])
    require(len(excluded)==len(manifest['device_only']) and all(k.startswith('host-api/') for k in excluded),
            '范围排除错误')
    require(not (inherited & manual.keys() or inherited & excluded or manual.keys() & excluded)
            and current.keys()==inherited|manual.keys()|excluded, '当前实现缺少审查或范围重叠')
    rust = source_digests()
    require(sdk['success'] and sdk['source_unchanged'] and sdk['source_digests']==rust and
            sdk['archive_sha256']==sha(ROOT/sdk['archive']), 'SDK 与当前源码不一致')
    suite, = [step for step in sdk['steps'] if 'test' in step['command'] and '--workspace' in step['command']]
    passed = Counter(re.findall(r'^test (.+?) \.\.\. ok$',suite['stdout'],re.M))
    require(suite['exit_code']==0 and sum(passed.values())==sdk['test_counts']['full-std'], 'SDK 测试记录不全')
    require(identity['success'] and identity['source_unchanged'] and identity['source_digests']==rust
            and identity['junit_sha256']==sha(args.junit), '宿主身份对照来源不符')
    cases = index(identity['cases'],'id')
    require(len(cases)==identity['tests'] and all(row['passed'] and row['java']==row['rust']==row['expected']
            for row in cases.values()), '宿主身份用例有失败')
    reviewed = {}
    for k,r in manual.items():
        require(r['sha256']==current[k] and r['entry_points'] and r['assessment'],k+' 的增量未复审')
        require(r['rust_sources'] and all(f in rust for f in r['rust_sources']), k+' 缺少 Rust 实现')
        require(all(passed[t]==1 for t in r['tests']), k+' 缺少唯一通过的 SDK 用例')
        ids = []
        if 'host_identity_field' in r:
            fields = ['trace'] if r['host_identity_field']=='trace' else ['task','attempt','epoch']
            ids = sorted(i for i in cases if i.split('-')[0] in fields)
            require(all(any(i.startswith(f+'-') for i in ids) for f in fields),k+' 未验证宿主身份')
        require(r['tests'] or ids,k+' 无对应执行记录')
        reviewed[k] = dict(r, identity_cases=ids)
    return dict(success=True, tests=len(current), commit=manifest['commit'], implementation_sha256=current,
                inherited=sorted(inherited), current_reviews=reviewed, device_only=sorted(excluded),
                sources={str(p.resolve().relative_to(ROOT)):sha(p) for p in
                         (Path(__file__),manifest_path,archive,args.junit,args.frozen_review,args.sdk,args.identity)},
                scope='逐文件核对当前 Git 归档、历史审查与变更裁定。通用身份纳入混合文件审查，设备专属实现逐名列出。运行断言及剩余缺陷各有独立证据。')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--historical-reference', action='store_true', required=True,
                        help='复现历史提交 b6aed90 的证据。当前入口为 tools/review_jvm_update.py')
    for name in ('junit','frozen-review','sdk','identity','report'):
        parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args()
    if ROOT!=(Path.home() / 'parrot/lang/scheme') or Path.cwd()!=ROOT:
        parser.error('只允许在指定远端运行')
    for path in (args.junit, args.frozen_review, args.sdk, args.identity, args.report):
        path.resolve().relative_to(ROOT/'docs/evidence')
    with args.report.open('x') as stream:
        out=dict(success=False,execution=context())
        try:
            out.update(audit(args))
        except (OSError,KeyError,ValueError,tarfile.TarError) as exc:
            out['error']=str(exc)
        json.dump(out,stream,ensure_ascii=False,indent=2)
    print({k:out[k] for k in ('success','tests','error') if k in out})
    return 0 if out['success'] else 1


if __name__=='__main__':
    raise SystemExit(main())
