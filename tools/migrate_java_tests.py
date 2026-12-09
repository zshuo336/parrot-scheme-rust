#!/usr/bin/env python3
"""通过 JDK AST 建立全部 Java 语言测试清单，生成可直接 cargo test 的 Rust 对照断言。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def rust_string(value):
    out = '"'
    for char in value:
        out += {'"': '\\"', '\\': '\\\\', '\n': '\\n', '\r': '\\r', '\t': '\\t', '\0': '\\0'}.get(
            char, f"\\u{{{ord(char):x}}}" if ord(char) < 32 else char)
    return out + '"'


def main():
    from current_java_migration import MANUAL, current_catalog
    from current_jvm import current_manifest

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output-dir', type=Path, required=True,
                        help='远端 .runtime 下的新目录，用于审查生成的 Rust 和清单')
    args = parser.parse_args()
    if ROOT != Path.home() / 'parrot/lang/scheme':
        parser.error('只允许在指定远端执行')
    out = (ROOT / args.output_dir).resolve()
    out.relative_to(ROOT / '.runtime')
    if out.exists():
        parser.error('请使用新的生成目录')
    manifest_path = current_manifest()
    manifest_sha = hashlib.sha256(manifest_path.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(dir=ROOT / '.env') as work:
        catalog, catalog_sha, snapshot = current_catalog(work)
    manual = json.loads(MANUAL.read_bytes())
    unchanged_test_files = {item['path'] for item in catalog['files']
                            if manual['java_files'].get(item['path']) == item['sha256']}
    manual_to_review = []
    manual_ids = {point for group in manual['groups'] for point in group['assertions']}
    catalog['cases'] = [case for case in catalog['cases'] if case['id'] not in manual_ids]
    for method in catalog['methods']:
        for assertion in method['assertions']:
            if assertion['id'] in manual_ids:
                assertion.pop('case', None)
                if method['file'] in unchanged_test_files:
                    assertion['status'] = '已登记人工映射，执行结果见迁移验收'
                else:
                    assertion['status'] = '源文件已变化，人工映射待复核'
                    manual_to_review.append(assertion['id'])
    catalog['catalog_tool_sha256'] = hashlib.sha256((ROOT / 'tools/JavaTestCatalog.java').read_bytes()).hexdigest()
    catalog['scope'] = {'included': ['core/src/test/**', 'cli/src/test/**'],
                        'separate_catalogs': [{'module': 'host-api', 'tool': 'tools/run_sdk_host_suite.py',
                                               'reason': '通用宿主按 T03-06 逐方法验收，平台 UI 及设备业务按源代码裁定。'}]}
    lines = ['// 由 tools/migrate_java_tests.py 从冻结 Java AST 生成。不得手工删除失败用例。',
             'use parrot_scheme_rust::{Vm, Datum, Limits, read};',
             'fn observe(program:&str,part:&str)->String {',
             '    if part=="write" { return program.to_string(); }',
             '    let mut forms=read(program,&Limits::default()).unwrap(); let last=forms.pop().unwrap();',
             '    let expr=if part=="components" { Datum::list(vec![Datum::symbol("let"),Datum::list(vec![Datum::list(vec![Datum::symbol("numeric-result"),last])]),Datum::list(vec![Datum::symbol("list"),Datum::list(vec![Datum::symbol("real-part"),Datum::symbol("numeric-result")]),Datum::list(vec![Datum::symbol("imag-part"),Datum::symbol("numeric-result")])])]) } else { Datum::list(vec![Datum::symbol(part),last]) };',
             '    forms.push(expr);forms.iter().map(Datum::write).collect::<Vec<_>>().join(" ")',
             '}',
             'fn floating(s:&str)->f64 { match s { "+inf.0"|"Infinity"=>f64::INFINITY,"-inf.0"|"-Infinity"=>f64::NEG_INFINITY,"+nan.0"|"NaN"=>f64::NAN,_=>s.split(\'|\').next().unwrap().parse().unwrap() } }',
             'fn near(id:&str,actual:f64,expected:f64,tolerance:&str) {',
             '    if tolerance=="relative" { if expected==0.0 || !expected.is_finite() { assert!(actual.to_bits()==expected.to_bits() || actual.is_nan()&&expected.is_nan(),"{id}: {actual} != {expected}"); } else { assert!((actual/expected-1.0).abs()<=4e-13,"{id}: {actual} != {expected}"); } }',
             '    else { let n=expected.abs();let ulp=if n==0.0 {f64::from_bits(1)} else {let exponent=((n.to_bits()>>52)&2047) as i32; if exponent>52 { f64::from_bits(((exponent-52) as u64)<<52) } else { f64::from_bits(1u64<<(exponent.max(1)-1)) }}; let times=if tolerance=="ulp3" {3.0} else {2.0};assert!(actual==expected || actual.is_nan()&&expected.is_nan() || (actual-expected).abs()<=ulp*times,"{id}: {actual} != {expected} within {times} ULP"); }',
             '}',
             'fn check(id: &str, program: &str, mode: &str, expected: &str) {',
             '    if mode.starts_with("float:") || mode.starts_with("components:") {',
             '        let parts=mode.split(\':\').collect::<Vec<_>>();let components=parts[0]=="components";',
             '        let result=Vm::default().eval(&observe(program,if components {"components"} else {parts[1]})).expect(id);',
             '        let actual=&result.values[0];let actual=actual.trim_matches([\'(\',\')\']).split_whitespace().map(floating).collect::<Vec<_>>();let expected=expected.split(\',\').map(floating).collect::<Vec<_>>();',
             '        assert_eq!(actual.len(),expected.len(),"{id}");for (a,e) in actual.into_iter().zip(expected) {near(id,a,e,parts.last().unwrap());}return;',
             '    }',
             '    let result = Vm::default().eval(program);',
             '    match mode {',
             '        "error" => { let failure=result.expect_err(id); assert_eq!(failure.kind.code(), expected, "{id}: {failure:?}"); },',
             '        "error_any" => { result.expect_err(id); },',
             '        "value_count" => assert_eq!(result.expect(id).values.len().to_string(), expected, "{id}: {program}"),',
             '        "write" => { let result=result.expect(id); let actual=result.values.last().map(String::as_str).unwrap_or("#<unspecified>"); assert_eq!(actual,expected,"{id}: {program}"); },',
             '        _ => panic!("Unknown migrated test mode: {mode}"),',
             '    }', '}', '']
    for index, case in enumerate(catalog['cases']):
        name = ''.join(c.lower() if c.isalnum() and c.isascii() else '_' for c in case['id'])
        lines.append(f'#[test] fn java_{index:04}_{name}() {{')
        for sample_index, sample in enumerate(case.get('samples', [case])):
            sample_id = case['id'] + (f' [输入 {sample_index+1}]' if 'samples' in case else '')
            lines.append('    check(' + ', '.join(map(rust_string, [sample_id, sample['program'], sample['mode'], sample['expected']])) + ');')
        lines.append('}')
    exports = ['// 从 Java 冻结标准库声明生成。声明不代表实现已通过验收。',
               '#[cfg(test)]', '#[path = "standard_library_tests.rs"]', 'mod tests;',
               'pub(crate) const STANDARD: &[(&str, &[&str], &[&str])] = &[']
    for name, entry in catalog['standard_libraries'].items():
        exports.append('    (' + rust_string(name.replace('.', ' ')) + ', &[' + ', '.join(map(rust_string, entry['values'])) + '], &[' + ', '.join(map(rust_string, entry['syntax'])) + ']),')
    exports.append('];')
    assertions = [a for method in catalog['methods'] for a in method['assertions']]
    current_ids = {point['id'] for point in assertions}
    generated_ids = {case['id'] for case in catalog['cases']}
    unmapped = sorted(current_ids - generated_ids - manual_ids)
    summary = {'files': len(catalog['files']), 'test_methods': len(catalog['methods']),
               'assertions': len(assertions), 'generated_rust_assertions': len(catalog['cases']),
               'generated_input_samples': sum(len(c.get('samples', [c])) for c in catalog['cases']),
               'unmapped_assertions': unmapped, 'manual_review_required': sorted(manual_to_review),
               'removed_manual_assertions': sorted(manual_ids - current_ids)}
    summary.update(upstream=snapshot['upstream'], revision=snapshot['base_commit'],
                   archive_sha256=snapshot['archive_sha256'], manifest_sha256=manifest_sha,
                   catalog_sha256=catalog_sha, manual_assertions=len(manual_ids & current_ids))
    if hashlib.sha256(current_manifest().read_bytes()).hexdigest() != manifest_sha:
        parser.error('生成期间当前快照发生变化')
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent) as work:
        stage = Path(work) / 'generated'
        stage.mkdir()
        for filename, source in [('java_language.rs', lines), ('standard_libraries.rs', exports)]:
            formatted = subprocess.check_output(['rustfmt', '--edition', '2024', '--emit', 'stdout'],
                                                input='\n'.join(source) + '\n', text=True, cwd=ROOT)
            (stage / filename).write_text(formatted)
        (stage / 'java-tests.json').write_text(json.dumps(catalog, ensure_ascii=True, indent=2) + '\n')
        (stage / 'java-test-migration.json').write_text(json.dumps(summary, ensure_ascii=False, indent=2) + '\n')
        stage.rename(out)
    print(json.dumps(summary, ensure_ascii=False))


if __name__ == '__main__':
    main()
