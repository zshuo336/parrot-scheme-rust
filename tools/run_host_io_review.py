#!/usr/bin/env python3
"""在冻结JVM及Rust上执行宿主边界审查反例，保留双方原始结果。"""
import argparse
import json
from pathlib import Path
import subprocess

from compat import digest
from jvm_cli_artifacts import current_cli_identity, probe_classpath
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端运行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--probe', choices=['borrowed-stream', 'pending-order', 'executor-admission', 'native-boundary', 'json-boundary', 'repl-boundary', 'debugger-boundary', 'formatter-boundary'], default='borrowed-stream')
    args = parser.parse_args()
    path = (ROOT / args.report).resolve()
    path.relative_to(ROOT / 'docs/evidence')
    if path.exists():
        raise SystemExit('报告已存在，复验需使用新批次')
    before = source_digests()
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    output = ROOT / '.env/host-io-review' / path.stem
    output.mkdir(parents=True, exist_ok=False)
    pending = args.probe == 'pending-order'
    executor = args.probe == 'executor-admission'
    native = args.probe == 'native-boundary'
    json_boundary = args.probe == 'json-boundary'
    repl_boundary = args.probe == 'repl-boundary'
    debugger_boundary = args.probe == 'debugger-boundary'
    formatter_boundary = args.probe == 'formatter-boundary'
    cli_boundary = json_boundary or repl_boundary or formatter_boundary
    probe = ('PendingCompletionOrderProbe' if pending else 'ExecutorAdmissionProbe' if executor
             else 'NativeBoundaryProbe' if native else 'JsonBoundaryProbe' if json_boundary
             else 'ReplBoundaryProbe' if repl_boundary
             else 'DebuggerBoundaryProbe' if debugger_boundary
             else 'FormatterBoundaryProbe' if formatter_boundary
             else 'BorrowedStreamFlushProbe')
    commands = [
        ['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath,
         '-d', str(output), str(ROOT / 'tools' / (probe + '.java'))],
        ['java', '-cp', str(output) + ':' + classpath,
         'parrot.lang.scheme.cli.' + probe if cli_boundary
         else 'parrot.lang.scheme.' + probe if pending or native or debugger_boundary else probe],
        ['cargo', 'test', '--offline', '--locked', '-p',
         'parrot-scheme-rust-cli' if cli_boundary else 'parrot-scheme-rust',
         *(['--lib', 'pending::tests'] if pending else ['--lib', 'executor::tests'] if executor
           else ['--lib', 'native::tests'] if native
           else ['--test', 'java_cli', 'content_length_trims_all_java_ascii_control_boundaries'] if json_boundary
           else ['--test', 'java_cli', 'repl::repl_'] if repl_boundary
           else ['--test', 'java_cli', 'formatter::formatter_output_'] if formatter_boundary
           else ['--test', 'java_runtime', 'java_interaction::debugger_'] if debugger_boundary
           else ['--test', 'java_runtime', 'java_host_io']),
         '--', '--test-threads=1', '--format=pretty'],
    ]
    if executor:
        commands.append(['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
                         '--test', 'java_runtime', 'java_executor::', '--', '--test-threads=1', '--format=pretty'])
    steps = []
    for command in commands:
        run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True, timeout=180)
        steps.append({'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr})
        if run.returncode:
            break
    expected_java = ['PASS\twrite-order', 'PASS\tcatchable-write-flush', 'PASS\tclosed-after-failed-flush', 'PASS\texpansion-session-flush', 'PASS\texpansion-split-utf8', 'PASS\texpansion-final-utf8']
    rust_names = ['borrowed_output_flushes_after_every_octet_in_program_order',
                  'a_write_flush_failure_is_catchable_at_the_requested_port_before_later_bytes',
                  'borrowed_output_close_flushes_once_and_remains_closed_after_failure',
                  'expansion_session_flushes_once_after_all_transformer_applications',
                  'expansion_applications_preserve_pending_utf8_octets',
                  'expansion_finalization_preserves_trailing_incomplete_utf8']
    prefix = 'java_host_io::'
    scope = '冻结JVM与Rust的逐字节写入刷新顺序、可捕获刷新错误端口身份、关闭失败后状态、共享展开会话单次最终刷新、跨宏应用UTF8字节片段及终结残缺字节6项审查反例；不替代完整迁移和工程验收。'
    if pending:
        expected_java = ['PASS\tlate-before-shape', 'PASS\tactive-shape-recoverable']
        rust_names = ['late_completions_are_rejected_before_result_shape_validation',
                      'invalid_active_completion_does_not_terminate_the_operation']
        prefix = 'pending::tests::'
        scope = '冻结JVM与Rust的终结或超时后先拒绝迟到结果、活动操作非法结果不终结2项审查反例；不替代完整迁移和工程验收。'
    elif executor:
        expected_java = ['PASS\tadmission-bounds', 'PASS\towner-before-publication',
                         'PASS\tshutdown-cancel-window', 'PASS\towner-before-duration']
        rust_names = ['admission_parameters_match_jvm_bounds',
                      'queued_cancellation_retires_payload_on_owner_before_releasing_capacity']
        prefix = 'executor::tests::'
        scope = '冻结JVM与Rust的执行器参数边界、所有者清理后发布及释放容量、shutdown清理窗口取消返回false、owner自等待先于期限转换4项审查反例；Rust另检查提交载荷在所有者线程释放。'
    elif native:
        expected_java = ['PASS\tutf16-export-boundary', 'PASS\tcancel-before-registration']
        rust_names = ['native_export_name_limit_counts_utf16_units',
                      'cancelled_pending_registration_does_not_allocate_identity_or_run_cleanup']
        prefix = 'native::tests::'
        scope = '冻结JVM与Rust的UTF16导出名边界、取消先于pending注册2项审查反例；Rust另检查导出名可实际调用、操作身份不消耗及清理无副作用。'
    elif json_boundary:
        expected_java = ['PASS\tascii-trim-boundaries']
        rust_names = ['content_length_trims_all_java_ascii_control_boundaries']
        prefix = 'json_io::'
        scope = '冻结JVM与Rust的Content-Length两端33乘33共1089种ASCII控制字符组合及非trim边界对照；1项回归，不将循环样本数冒充测试数。'
    elif repl_boundary:
        expected_java = ['PASS\texact-colon', 'PASS\tjava-whitespace', 'PASS\tautomatic-trace',
                         'PASS\tconsecutive-trace', 'PASS\tempty-diagnostics', 'PASS\tbreakpoint-list']
        rust_names = ['repl_commands_consume_exactly_one_colon', 'repl_commands_use_java_whitespace_boundaries',
                      'repl_trace_prints_automatically_and_clear_does_not_replay_history',
                      'repl_trace_covers_successive_submissions_and_history_rollover',
                      'repl_empty_failure_and_stack_have_explicit_results',
                      'repl_breakpoint_listing_uses_public_locations']
        prefix = 'repl::'
        scope = '冻结JVM与Rust的REPL单冒号、Java空白集合、自动trace及clear/reset、连续提交及1024条历史回绕、空错误/调用栈和公开断点列表6项行为对照。'
    elif debugger_boundary:
        expected_java = ['PASS\tidentity-state-units', 'PASS\tdependency-units', 'PASS\toperation-cleanup',
                         'PASS\tquery-rejection', 'PASS\tsnapshot-bounds', 'PASS\tbinding-count-boundary']
        rust_names = ['debugger_identity_state_and_logical_units_are_observable',
                      'debugger_units_count_submissions_and_unique_library_dependencies',
                      'debugger_operations_include_immediate_async_calls_and_cleanup_failures',
                      'debugger_invalid_frame_and_nonclosure_disassembly_are_rejected',
                      'debugger_snapshots_bound_frames_and_locals_and_report_all_truncation',
                      'debugger_binding_restrictions_match_jvm_before_execution']
        prefix = 'java_interaction::'
        scope = '冻结JVM与Rust公开调试快照身份/状态、逻辑编译单元、异步操作和清理失败、非法查询拒绝、128帧/局部截断及4种绑定形式128/129边界六组合同；不比较进程身份文本或不同指令集计数。'
    elif formatter_boundary:
        expected_java = ['PASS\tintrinsic-source-boundary', 'PASS\tsupplementary-byte-boundary', 'PASS\texpanded-output-reparse']
        rust_names = ['formatter_output_still_checks_intrinsic_source_bytes',
                      'formatter_output_supplementary_byte_boundary',
                      'formatter_output_reparse_checks_expanded_utf8_bytes']
        prefix = 'formatter::'
        scope = '冻结JVM与Rust格式化公开接口三组边界：输入Reader固有一MiB UTF8上限、补充平面恰上限及超限、缩进扩大后的输出须再次Reader检查；不替代完整迁移和工程验收。'
    executor_checks = ['completion_and_termination_wait_for_cleanup', 'owner_callbacks_cannot_wait_on_own_executor'] if executor else []
    success = (len(steps) == len(commands) and all(step['exit_code'] == 0 for step in steps)
               and steps[1]['stdout'].splitlines() == expected_java
               and all(f'test {prefix}{name} ... ok' in steps[2]['stdout'] for name in rust_names)
               and all(f'test java_executor::{name} ... ok' in steps[-1]['stdout'] for name in executor_checks)
               and before == source_digests() and reference == current_cli_identity(ROOT))
    report = {'schema_version': 1, 'success': success, 'tests': len(rust_names) + len(executor_checks), 'steps': steps,
              'source_unchanged': before == source_digests() and reference == current_cli_identity(ROOT), 'source_digests': before,
              'jvm_reference': reference, 'execution': context(),
              'probe_sha256': digest(ROOT / 'tools' / (probe + '.java')),
              'scope': scope}
    with path.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({'success': success, 'tests': report['tests']}))
    for step in steps:
        if step['exit_code']:
            print(step['stdout'][-6000:] + step['stderr'][-6000:])
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
