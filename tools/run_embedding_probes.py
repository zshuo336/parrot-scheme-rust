#!/usr/bin/env python3
"""用 Cargo 返回的确切产物启动独立进程，验收公开嵌入 API 的三组合同。"""
import hashlib
import json
from pathlib import Path
import subprocess
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
PROBES = {
    'fiber': [
        'java_fiber::java_engine::probe_slices',
        'java_fiber::java_engine::probe_callback_handoff',
        'java_fiber::java_engine::probe_immediate_multiple_values',
        'java_fiber::java_engine::probe_timeout',
        'java_fiber::java_engine::probe_cancellation',
        'java_fiber::java_engine::probe_failure_recovery',
    ],
    'executor': [
        'java_executor::runnable_fiber_does_not_starve_waiting',
        'java_executor::concurrent_submissions_one_owner_independent_globals',
        'java_executor::admission_counts_waiting_and_queued',
        'java_executor::queued_cancellation_skips_compilation',
        'java_executor::suspended_cancellation_retires_before_publication',
        'java_executor::timeout_wakes_owner_and_runs_handlers',
        'java_executor::close_retires_active_and_queued_on_owner',
        'java_executor::failures_do_not_poison_other_work',
        'java_executor::command_line_multivalues_exit_and_early_wakeup',
    ],
    'compilation_cancellation': [
        'java_cancellation::pre_cancelled_input_precedes_parsing_and_macro_effects',
        'java_cancellation::pre_cancelled_reader_rejects_empty_invalid_utf8_and_incomplete_input',
        'java_cancellation::cancellation_during_transformer_initialization_stops_vm',
        'java_cancellation::cancellation_during_transformer_application_stops_vm',
        'java_cancellation::runtime_environment_cannot_catch_or_continue_cancelled_compilation',
        'java_fiber::expansion_rejects_pending_without_cancelling_caller',
        'java_executor::cancelled_compilation_never_enrolls_and_executor_recovers',
    ],
}


def sources():
    paths = [Path(__file__), ROOT / 'crates/scheme/tests/java_runtime.rs',
             *sorted((ROOT / 'crates/scheme/tests/support').glob('*.rs'))]
    return {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths}


def main():
    before = sources()
    command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
               '--test', 'java_runtime', '--no-run', '--message-format=json']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=300)
    if build.returncode:
        print(build.stderr)
        return build.returncode
    artifacts = [json.loads(line) for line in build.stdout.splitlines()]
    executable = next(item['executable'] for item in artifacts if item.get('reason') == 'compiler-artifact'
                      and item.get('target', {}).get('name') == 'java_runtime' and item.get('executable'))
    cases = []
    for name, tests in PROBES.items():
        runs = []
        for test in tests:
            argv = [executable, '--exact', test, '--test-threads=1', '--format=pretty']
            run = subprocess.run(argv, cwd=ROOT, capture_output=True, text=True, timeout=20)
            passed = run.returncode == 0 and f'test {test} ... ok' in run.stdout and '1 passed; 0 failed' in run.stdout
            runs.append({'command': argv, 'passed': passed, 'exit_code': run.returncode,
                         'stdout': run.stdout, 'stderr': run.stderr})
        passed = all(run['passed'] for run in runs)
        cases.append({'id': name, 'passed': passed, 'processes': len(runs), 'runs': runs})
        print(f'{name}: {sum(r["passed"] for r in runs)}/{len(runs)}', flush=True)
    unchanged = before == sources()
    report = {'schema_version': 1, 'execution': context(), 'build_command': command,
              'sources': before, 'unchanged_during_verification': unchanged,
              'executable': executable, 'cases': cases,
              'passed': unchanged and all(case['passed'] for case in cases)}
    (ROOT / 'docs/evidence/embedding-probes.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
