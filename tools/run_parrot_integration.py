#!/usr/bin/env python3
"""在远端隔离环境验证固定Parrot快照上的真实Actor协议。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]


def sources():
    paths = [*ROOT.joinpath('adapters/parrot').rglob('*.rs'),
             *ROOT.joinpath('adapters/parrot').glob('Cargo.*'),
             *[path for path in ROOT.joinpath('crates/scheme').rglob('*')
               if path.is_file()],
             ROOT / 'compat/parrot-baseline.json', ROOT / 'Cargo.toml', ROOT / 'Cargo.lock',
             ROOT / 'tools/run_parrot_integration.py', ROOT / 'tools/prepare_parrot_snapshot.py']
    baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
    snapshot = ROOT / baseline['snapshot']
    frozen = json.loads((snapshot.parent / (baseline['revision'] + '.json')).read_text())
    if frozen['baseline'] != baseline:
        raise ValueError('Parrot来源清单不符')
    for name, expected in frozen['files'].items():
        path = snapshot / name
        if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError('Parrot冻结文件改变: ' + name)
        paths.append(path)
    return {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(paths)}


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('集成测试只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--parrot-candidate', type=Path, help='显式验证独立许可候选，原适配器及冻结框架保持只读')
    args = parser.parse_args()
    report = (ROOT / args.report).resolve()
    report.relative_to(ROOT / 'docs/evidence')
    if report.exists():
        raise SystemExit('拒绝覆盖旧报告，请使用新批次')
    baseline = json.loads((ROOT / 'compat/parrot-baseline.json').read_text())
    manifest = 'adapters/parrot/Cargo.toml'
    licensed, candidate_path = None, None
    if args.parrot_candidate:
        from parrot_license_candidate import digest, file_digests, licensed_manifest, validate
        candidate_path = (ROOT / args.parrot_candidate).resolve()
        licensed = validate(candidate_path)
        manifest = str(licensed_manifest(licensed, ROOT / '.env/parrot-licensed-integration' / report.stem))

    def candidate_sources():
        result = sources()
        if licensed:
            if validate(candidate_path) != licensed:
                raise ValueError('独立许可候选改变')
            for path in [candidate_path, ROOT / 'compat/parrot-license-policy.json',
                         ROOT / licensed['patch'], ROOT / 'tools/parrot_license_candidate.py']:
                result[str(path.relative_to(ROOT))] = digest(path)
            adapter = Path(manifest).parent
            for name, value in file_digests(adapter).items():
                result[str((adapter / name).relative_to(ROOT))] = value
        return result

    before = candidate_sources()
    target = ROOT / '.env/target-parrot-adapter' / baseline['revision']
    environment = dict(os.environ, CARGO_TARGET_DIR=str(target))
    commands = [
        ['cargo', 'fmt', '--manifest-path', manifest, '--', '--check'],
        ['cargo', 'clippy', '--offline', '--locked', '--manifest-path', manifest,
         '--all-targets', '--no-deps', '--', '-D', 'warnings'],
        ['cargo', 'test', '--offline', '--locked', '--manifest-path', manifest,
         '--', '--test-threads=1', '--show-output'],
    ]
    steps = []
    for command in commands:
        print('执行 ' + ' '.join(command), flush=True)
        result = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=900)
        steps.append({'command': command, 'exit_code': result.returncode,
                      'stdout': result.stdout, 'stderr': result.stderr})
        if result.returncode:
            print(result.stdout[-8000:] + result.stderr[-8000:])
            break
    expected = ['bounded_actor_configuration', 'real_actor_slices_generation_values_and_source_failures',
                'cancellation_and_queued_old_resume_do_not_touch_next_generation',
                'asynchronous_resume_stop_and_late_callback_use_real_actor',
                'asynchronous_deadline_retires_then_allows_next_generation',
                'framework_shutdown_retires_a_waiting_vm_without_a_stop_message',
                'error_snapshot_releases_roots_and_host_causes_recursively',
                'held_failure_reply_does_not_keep_the_actor_heap_alive',
                'generations_retire_callbacks_once_across_repeated_cancel_and_success',
                'concurrent_completion_and_cancel_agree_on_one_terminal_reply',
                'cleanup_error_survives_actor_cancel_resume_and_stop']
    summaries = (re.findall(r'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;.*?(\d+) filtered out;',
                           steps[-1]['stdout']) if len(steps) == len(commands) else [])
    success = (len(steps) == len(commands) and all(step['exit_code'] == 0 for step in steps)
               and all(f'test {name} ... ok' in steps[-1]['stdout'] for name in expected)
               and bool(summaries) and all(int(failed) == int(ignored) == int(filtered) == 0
                   for _, failed, ignored, filtered in summaries)
               and before == candidate_sources())
    tests_run = sum(int(passed) + int(failed) for passed, failed, _, _ in summaries)
    data = {'schema_version': 1, 'success': success, 'tests': tests_run,
            'planned_tests': len(expected), 'steps': steps,
            'source_digests': before, 'source_unchanged': before == candidate_sources(),
            'parrot_baseline': baseline, 'cargo_target_directory': str(target), 'execution': context(),
            'parrot_license_candidate': ({'report': str(candidate_path.relative_to(ROOT)),
                                         'sha256': digest(candidate_path),
                                         'patch_sha256': licensed['patch_sha256']}
                                        if licensed else None),
            'scope': '固定 Parrot Thread Actor 的执行协议、错误快照、超时、停止、框架关闭及多代异步完成与取消。取消耗时来自本次远端 Linux 进程。'}
    with report.open('x') as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': tests_run, 'planned_tests': len(expected)}))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
