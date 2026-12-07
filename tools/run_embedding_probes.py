#!/usr/bin/env python3
"""用 Cargo 返回的确切产物在仓库外启动独立进程，验收公开嵌入 API 合同。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from evidence_context import context

ROOT = Path(__file__).resolve().parents[1]
PROBES = {
    'vm_contract': [
        'java_public_probes::vm_contract_probe_keeps_all_public_checks',
        'java_compilation_inspector::disassembly_visits_nested_closures_and_libraries_without_initializers',
        'java_compilation_inspector::malformed_and_cancelled_compilation_do_not_poison_following_inspections',
        'java_compilation_inspector::resource_failure_is_not_swallowed_and_owner_is_reusable',
        'java_final_language::pattern_identity_in_both_syntax_rules_paths',
    ],
    'compilation_tools': [
        'java_public_probes::compilation_tools_probe_keeps_expansion_and_external_token_checks',
        'java_compilation_inspector::records_real_nested_expansions_without_running_program_body',
        'java_compilation_inspector::preserves_introduction_identity_and_source_revision',
        'java_interaction_boundaries::externally_cancelled_token_is_not_reset_by_preview_or_submission',
    ],
    'intrinsic_limits': [
        'java_public_probes::intrinsic_probe_keeps_macro_handler_port_state_wind_and_session_reuse',
        'java_intrinsic_limits::uncaught_restriction_does_not_poison_interaction',
        'java_intrinsic_limits::exact_magnitude_exponent_conversion_limits_are_catchable',
        'java_intrinsic_limits::string_and_unicode_expansion_limits_are_catchable',
        'java_intrinsic_limits::ordinary_and_callback_readers_raise_restrictions_for_legal_deep_data',
        'java_intrinsic_limits::eval_datum_and_compiler_limits_use_calling_handler',
        'java_intrinsic_limits::structural_hash_condition_and_record_depth_limits_are_catchable',
        'java_intrinsic_limits::explicit_allocation_work_and_instruction_limits_remain_host_failures',
        'java_intrinsic_limits::cancellation_remains_host_failure_with_a_language_handler',
    ],
    'control_depth': [
        'java_public_probes::control_depth_probe_keeps_every_original_5000_level_shape',
        'java_boundary_models::deep_control_limits_and_call_trace_truncation_preserve_recovery',
        'java_final_language::generated_definition_region_preserves_tail_multivalues',
    ],
    'retained_input': [
        'java_final_language::retained_bindings_preserve_each_public_contract_and_reject_imported_declarations',
    ],
    'implementation_restrictions': [
        'java_public_probes::implementation_restriction_probe_keeps_all_domain_and_maximum_length_cases',
        'java_final_language::rejected_interaction_capacity_preserves_old_bindings',
        'java_intrinsic_limits::uncaught_restriction_does_not_poison_interaction',
        'java_intrinsic_limits::rejected_file_capacity_allows_close_and_descriptor_reuse',
        'java_intrinsic_limits::exact_magnitude_exponent_conversion_limits_are_catchable',
    ],
    'interaction_boundary': [
        'java_interaction_boundaries::native_submission_and_close_are_rejected_before_changing_idle_session',
        'java_interaction_boundaries::externally_cancelled_token_is_not_reset_by_preview_or_submission',
        'java_interaction_boundaries::external_cancellation_stops_compile_time_transformer_and_session_recovers',
    ],
    'diagnostics': [
        'java_call_trace::captures_real_calls_and_consumed_sites_without_debugger_state',
        'java_call_trace::tail_recursion_discards_history_and_non_tail_trace_is_bounded',
        'java_call_trace::source_revisions_survive_redefinition_and_engine_close',
        'java_call_trace::instruction_and_work_exhaustion_keep_emergency_traces_and_allow_recovery',
        'java_call_trace::cancelled_fibers_preserve_source_without_leaking_pending_cleanup',
        'java_source::source_revisions_retain_original_text_and_exact_utf8_slices',
        'java_source::source_lines_support_every_physical_ending_and_preserve_paragraph_separators',
        'java_source::old_closures_keep_their_original_text_after_redefinition',
        'java_input_inspection::classifies_input_without_execution_or_bindings',
        'java_input_inspection::malformed_input_keeps_exact_source_and_isolates_the_ledger',
        'java_input_inspection::repeated_previews_cannot_reset_ledger_and_new_session_recovers',
        'java_input_inspection::running_and_closed_sessions_reject_inspection',
    ],
    'work_budget': [
        'java_public_probes::work_probe_keeps_macro_foreign_values_and_executor_isolation',
        'java_resources::native_internal_work_is_bounded_and_the_next_evaluation_can_run',
        'java_resources::source_scanning_and_compilation_share_the_work_ledger',
        'java_resources::sliced_runtime_eval_cannot_reset_work_and_has_clean_retirement',
        'java_resources::persistent_interaction_work_is_monotonic_and_exhaustion_is_terminal',
        'java_resources::work_exhaustion_cannot_be_swallowed_by_guard',
        'java_resources::cancellation_precedes_native_work_and_allocation_failures',
    ],
    'primitive_cancellation': [
        'unit::owner_contract_tests::primitive_cancellation_propagates_through_runtime_macro_and_eval_and_retires_cleanly',
        'unit::primitive_cancellation_tests::printer_cancels_list_vector_bytes_string_and_escaped_symbol_loops',
        'java_cancellation::cancellation_during_transformer_application_stops_vm',
        'java_cancellation::runtime_environment_cannot_catch_or_continue_cancelled_compilation',
        'java_native::cancellation_at_boundaries',
        'java_control::budget_exhaustion_and_precancellation_leave_engine_reusable',
    ],
    'resource_budget': [
        'java_public_probes::resource_probe_keeps_two_mib_snapshot_repl_and_executor_policies',
        'java_resources::exhausted_allocation_preserves_failure_snapshot_and_interaction_state',
        'java_resources::continuation_restore_is_also_charged',
        'java_resources::interactions_do_not_reset_usage_on_each_input',
        'java_resources::executor_recovers_after_an_over_budget_task_with_a_fresh_ledger',
        'java_resources::retained_allocations_fail_before_the_host_heap',
        'java_resources::discarded_allocations_are_not_refunded_by_gc',
        'java_resources::guard_cannot_swallow_resource_failure',
        'java_resources::source_uses_utf8_and_explicit_library_inputs',
        'java_resources::fresh_evaluations_reset_and_include_compilation_cost',
        'java_resources::macro_initializer_and_runtime_share_allocation_quota',
        'java_resources::nested_eval_shares_the_outer_ledger',
        'java_resources::captures_consume_the_snapshot_domain',
        'java_resources::allocation_failure_finalizes_an_aliased_host_channel_once_outside_the_vm_budget',
        'java_resources::pending_retirement_does_not_inherit_the_evaluation_ledger',
    ],
    'compilation_resource': [
        'java_compilation_resources::long_import_prefixes_reserve_before_concatenating_exports',
        'java_compilation_resources::prefix_copying_consumes_work_and_preserves_binding_identity',
        'java_compilation_resources::import_phase_products_share_evaluation_allocation_budget',
        'java_cancellation::cancellation_during_transformer_initialization_stops_vm',
    ],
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="将本批结果保存至新的证据文件")
    args = parser.parse_args()
    destination = args.report or ROOT / "docs/evidence/embedding-probes.json"
    if args.report:
        destination.resolve().relative_to((ROOT / "docs/evidence").resolve())
        if destination.exists():
            parser.error("证据文件已存在")
    before = sources()
    command = ['cargo', 'test', '--offline', '--locked', '-p', 'parrot-scheme-rust',
               '--lib', '--test', 'java_runtime', '--no-run', '--message-format=json']
    build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=300)
    if build.returncode:
        print(build.stderr)
        return build.returncode
    artifacts = [json.loads(line) for line in build.stdout.splitlines()]
    executable = next(item['executable'] for item in artifacts if item.get('reason') == 'compiler-artifact'
                      and item.get('target', {}).get('name') == 'java_runtime' and item.get('executable'))
    unit_executable = next(item['executable'] for item in artifacts if item.get('reason') == 'compiler-artifact'
                           and item.get('target', {}).get('kind') == ['lib'] and item.get('executable'))
    cases = []
    probe_directory = ROOT / '.env/embedding-probe-workdir'
    probe_directory.mkdir(parents=True, exist_ok=True)
    for name, tests in PROBES.items():
        runs = []
        for test in tests:
            unit = test.startswith('unit::')
            actual_test = test.removeprefix('unit::') if unit else test
            argv = [unit_executable if unit else executable, '--exact', actual_test, '--test-threads=1', '--format=pretty']
            try:
                run = subprocess.run(argv, cwd=probe_directory, capture_output=True, text=True, timeout=20)
            except subprocess.TimeoutExpired as error:
                runs.append({'command': argv, 'passed': False, 'exit_code': None,
                             'stdout': (error.stdout or b'').decode(errors='replace'),
                             'stderr': (error.stderr or b'').decode(errors='replace'), 'timeout_seconds': 20})
                continue
            passed = run.returncode == 0 and f'test {actual_test} ... ok' in run.stdout and '1 passed; 0 failed' in run.stdout
            runs.append({'command': argv, 'passed': passed, 'exit_code': run.returncode,
                         'stdout': run.stdout, 'stderr': run.stderr})
        passed = all(run['passed'] for run in runs)
        cases.append({'id': name, 'passed': passed, 'processes': len(runs), 'runs': runs})
        print(f'{name}: {sum(r["passed"] for r in runs)}/{len(runs)}', flush=True)
    unchanged = before == sources()
    report = {'schema_version': 1, 'execution': context(), 'build_command': command,
              'sources': before, 'unchanged_during_verification': unchanged,
              'executable': executable, 'working_directory': str(probe_directory), 'cases': cases,
              'passed': unchanged and all(case['passed'] for case in cases)}
    with destination.open("x" if args.report else "w", encoding="utf-8") as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write("\n")
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
