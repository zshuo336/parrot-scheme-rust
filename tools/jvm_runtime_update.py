"""从冻结来源重建 11 月 26 日的非业务 JVM 运行时参考。"""
import json
import subprocess
from pathlib import Path

from jvm_reference_patch import ROOT, digest, prepare


def prepare_update(destination, *, reader_update=False, inline_scalar=False, port_read_all=False, executor_pause=False, sparse_symbols=False, division_limits=False, scalar_ports=False, power_parity=False, duplex_ports=False, rationalize_wide=False, temporary_eof=False, native_eol=False, file_redirection=False, directory_suffix=False, nondirectory_prefix=False, working_directory=False, polar_projection=False, blocked_file_operations=False, inverse_circular=False, ordered_traversal=False, binary32_rounding=False, collection_range=False, string_append_scalar=False, language_update=False, port_range=False, cons_star=False, equal_periods=False):
    cons_star |= equal_periods
    port_range |= cons_star
    language_update |= port_range
    string_append_scalar |= language_update
    collection_range |= string_append_scalar
    binary32_rounding |= collection_range
    ordered_traversal |= binary32_rounding
    inverse_circular |= ordered_traversal
    blocked_file_operations |= inverse_circular
    polar_projection |= blocked_file_operations
    working_directory |= polar_projection
    nondirectory_prefix |= working_directory
    directory_suffix |= nondirectory_prefix
    file_redirection |= directory_suffix
    native_eol |= file_redirection
    temporary_eof |= native_eol
    rationalize_wide |= temporary_eof
    duplex_ports |= rationalize_wide
    power_parity |= duplex_ports
    scalar_ports |= power_parity
    division_limits |= scalar_ports
    sparse_symbols |= division_limits
    executor_pause |= sparse_symbols
    port_read_all |= executor_pause
    manifest = json.loads((ROOT / 'compat/jvm-runtime-upstream-20261126.json').read_text())
    parent = prepare(Path(manifest['parent_patch']), destination)
    patch = ROOT / 'patches/jvm/runtime-upstream-20261126.patch'
    if digest(patch) != manifest['patch_sha256']:
        raise ValueError('上游运行时增量摘要不符')
    expected = parent['source_digests'].copy()
    for name, change in manifest['changes'].items():
        if change['role'] == 'outside-language':
            continue
        if change['role'] == 'approved-assert':
            if expected.get(name) != change['after']:
                raise ValueError('assert 与批准参考不符: ' + name)
            continue
        if change['role'] != 'delta' or expected.get(name) != change['before']:
            raise ValueError('父源不符: ' + name)
        expected[name] = change['after']
    subprocess.run(['patch', '--batch', '--fuzz=0', '--no-backup-if-mismatch',
                    '-p1', '-i', str(patch)], cwd=destination, check=True)
    actual = {str(path.relative_to(destination)): digest(path)
              for path in destination.rglob('*') if path.is_file()}
    if actual != expected:
        raise ValueError('运行时增量应用后的源码清单不符')
    result = dict(parent, source_digests=actual, runtime_delta=manifest,
                  additional_junit_methods=parent['additional_junit_methods'] + 7)
    overlays = []
    if reader_update or inline_scalar or port_read_all:
        overlays.append(('reader_delta', 'jvm-reader-upstream-20261127.json'))
    if inline_scalar or port_read_all:
        overlays.append(('inline_scalar_delta', 'jvm-reader-inline-scalar-20261201.json'))
    if port_read_all:
        overlays.append(('port_read_all_delta', 'jvm-custom-port-read-all-20261201.json'))
    if executor_pause:
        overlays.append(('executor_pause_delta', 'jvm-core-executor-pause-20261201.json'))
    if sparse_symbols:
        overlays.append(('sparse_symbol_delta', 'jvm-sparse-symbol-20261202.json'))
    if division_limits:
        overlays.append(('division_limits_delta', 'jvm-exact-division-20261202.json'))
    if scalar_ports:
        overlays.append(('scalar_ports_delta', 'jvm-scalar-ports-20261202.json'))
    if power_parity:
        overlays.append(('power_parity_delta', 'jvm-power-parity-20261202.json'))
    if duplex_ports:
        overlays.append(('duplex_ports_delta', 'jvm-duplex-ports-20261202.json'))
    if rationalize_wide:
        overlays.append(('rationalize_wide_delta', 'jvm-rationalize-wide-20261202.json'))
    if temporary_eof:
        overlays.append(('temporary_eof_delta', 'jvm-temporary-eof-20261202.json'))
    if native_eol:
        overlays.append(('native_eol_delta', 'jvm-native-eol-20261202.json'))
    if file_redirection:
        overlays.append(('file_redirection_delta', 'jvm-file-redirection-20261202.json'))
    if directory_suffix:
        overlays.append(('directory_suffix_delta', 'jvm-directory-suffix-20261202.json'))
    if nondirectory_prefix:
        overlays.append(('nondirectory_prefix_delta', 'jvm-nondirectory-prefix-20261203.json'))
    if working_directory:
        overlays.append(('working_directory_delta', 'jvm-engine-working-directory-20261203.json'))
    if polar_projection:
        overlays.append(('polar_projection_delta', 'jvm-polar-projection-20261203.json'))
    if blocked_file_operations:
        overlays.append(('blocked_file_operations_delta', 'jvm-blocked-file-operations-20261203.json'))
    if inverse_circular:
        overlays.append(('inverse_circular_delta', 'jvm-inverse-circular-20261203.json'))
    if ordered_traversal:
        overlays.append(('ordered_traversal_delta', 'jvm-ordered-traversal-20261203.json'))
    if binary32_rounding:
        overlays.append(('binary32_rounding_delta', 'jvm-binary32-rounding-20261203.json'))
    if collection_range:
        overlays.append(('collection_range_delta', 'jvm-collection-range-20261203.json'))
    if string_append_scalar:
        overlays.append(('string_append_scalar_delta', 'jvm-string-append-scalar-20261203.json'))
    if language_update:
        overlays.append(('language_update_delta', 'jvm-language-update-20261204.json'))
    if port_range:
        overlays.append(('port_range_delta', 'jvm-port-range-20261204.json'))
    if cons_star:
        overlays.append(('cons_star_delta', 'jvm-cons-star-20261204.json'))
    if equal_periods:
        overlays.append(('equal_periods_delta', 'jvm-equal-periods-20261204.json'))
    for key, filename in overlays:
        reader = json.loads((ROOT / 'compat' / filename).read_text())
        patch = ROOT / reader['patch']
        if digest(patch) != reader['patch_sha256']:
            raise ValueError('Reader 增量摘要不符')
        for name, (before, after) in reader['files'].items():
            if expected.get(name) != before:
                raise ValueError('Reader 父源不符: ' + name)
            expected[name] = after
        subprocess.run(['patch', '--batch', '--fuzz=0', '--no-backup-if-mismatch',
                        '-p1', '-i', str(patch)], cwd=destination, check=True)
        actual = {str(path.relative_to(destination)): digest(path)
                  for path in destination.rglob('*') if path.is_file()}
        if actual != expected:
            raise ValueError('Reader 增量应用后的源码清单不符')
        result[key] = reader
        result.update(source_digests=actual,
                      additional_junit_methods=result['additional_junit_methods'] + reader['additional_junit_methods'])
    return result
