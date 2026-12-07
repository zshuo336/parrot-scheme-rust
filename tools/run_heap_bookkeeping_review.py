#!/usr/bin/env python3
"""远端拒绝空闲索引预留，验证结构化资源错误、未计费及公开VM恢复。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import subprocess

from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def no_core():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--index-bytes', type=int, nargs='+', default=[4096, 8192, 16384])
    parser.add_argument('--diagnose', action='store_true')
    parser.add_argument('--root-registry', action='store_true')
    parser.add_argument('--import-mode', choices=['reference', 'datum'], default='reference')
    parser.add_argument('--no-default-features', action='store_true')
    args = parser.parse_args()
    if len(set(args.index_bytes)) != len(args.index_bytes) or any(
            value not in [2048, 4096, 8192, 16384] for value in args.index_bytes):
        parser.error('索引请求只允许互不重复的2048/4096/8192/16384')
    if args.root_registry and args.index_bytes != [2048]:
        parser.error('根登记表专项必须显式选择--index-bytes 2048')
    if args.import_mode == 'datum' and not args.root_registry:
        parser.error('datum导入只用于根登记表专项')
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    work = ROOT / '.env/heap-bookkeeping-review' / target.stem
    (work / 'src').mkdir(parents=True, exist_ok=False)
    probe = (ROOT / 'tools/HeapBookkeepingProbe.rs').read_bytes()
    (work / 'src/main.rs').write_bytes(probe)
    (work / 'Cargo.toml').write_text(
        '[package]\nname="scheme-heap-bookkeeping-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme')
        + '", default-features=' + ('false' if args.no_default_features else 'true') + '}\n')
    environment = dict(os.environ, CARGO_TARGET_DIR=str(work / 'target'))
    before = source_digests()
    steps, cases = [], []
    manifest = str(work / 'Cargo.toml')
    for command in [
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
    ]:
        run = subprocess.run(command, cwd=work, env=environment,
                             capture_output=True, text=True, timeout=600)
        steps.append({'command': command, 'exit_code': run.returncode,
                      'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    if len(steps) == 2 and all(step['exit_code'] == 0 for step in steps):
        for size in args.index_bytes:
            command = [str(work / 'target/release/scheme-heap-bookkeeping-review'), str(size)]
            command.extend(['diagnose' if args.diagnose else 'normal',
                            'root-registry' if args.root_registry else 'bookkeeping', args.import_mode])
            try:
                run = subprocess.run(command, cwd=work, capture_output=True, text=True,
                                     timeout=60, preexec_fn=no_core)
                step = {'command': command, 'exit_code': run.returncode,
                        'stdout': run.stdout, 'stderr': run.stderr}
            except subprocess.TimeoutExpired as error:
                step = {'command': command, 'exit_code': 124, 'timed_out': True,
                        'stdout': str(error.stdout), 'stderr': str(error.stderr)}
            steps.append(step)
            fields = step['stdout'].strip().split('\t')
            valid = (step['exit_code'] == 0 and len(fields) == 4
                     and fields[0] == str(size) and fields[1] == str(size)
                     and fields[2].isdigit() and fields[3] == 'true')
            case = {'index_bytes': size, 'passed': valid}
            if valid:
                case.update(failed_bytes=int(fields[1]), imports_before_failure=int(fields[2]))
            cases.append(case)
            print(json.dumps(case), flush=True)
    unchanged = before == source_digests()
    report = {'schema_version': 1,
              'success': len(cases) == len(args.index_bytes) and all(case['passed'] for case in cases) and unchanged,
              'tests': len(cases), 'passed': sum(case['passed'] for case in cases),
              'cases': cases, 'steps': steps, 'source_digests': before,
              'source_unchanged': unchanged, 'execution': context(),
              'index_bytes': args.index_bytes, 'diagnose': args.diagnose,
              'root_registry': args.root_registry,
              'import_mode': args.import_mode, 'no_default_features': args.no_default_features,
              'probe_sha256': hashlib.sha256(probe).hexdigest(),
              'tool_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              'scope': f'独立进程在公开原生{args.import_mode}导入窗口拒绝一次指定字节申请{args.index_bytes}；要求准确资源错误、失败累计账本不变、guard不能吞掉、原根保活及同VM求值和再导入恢复。no_default_features={args.no_default_features}，探针目标目录逐报告隔离。root_registry={args.root_registry}选择Host root registry错误并直接按登记表容量匹配，否则先观察arena大扩容再要求heap slot bookkeeping错误。默认4096/8192/16384匹配当前64位主机空闲索引后续增长；2048已由原始栈定位到Roots::keep登记表。布局选择不证明全部目标字宽、持续系统OOM、Arc分配或全部宿主分配可恢复。'}
    with target.open('x') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed']}))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
