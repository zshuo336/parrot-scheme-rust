#!/usr/bin/env python3
"""通过 JDK AST 建立全部 Java 语言测试清单，生成可直接 cargo test 的 Rust 对照断言。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def rust_string(value):
    out = '"'
    for char in value:
        out += {'"': '\\"', '\\': '\\\\', '\n': '\\n', '\r': '\\r', '\t': '\\t', '\0': '\\0'}.get(
            char, f"\\u{{{ord(char):x}}}" if ord(char) < 32 else char)
    return out + '"'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--java-root', type=Path, required=True)
    parser.add_argument('--java-home', type=Path, required=True)
    args = parser.parse_args()
    runtime = ROOT / '.runtime/test-catalog'
    runtime.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(args.java_home / 'bin/javac'), '-encoding', 'UTF-8', '-d', str(runtime),
                    str(ROOT / 'tools/JavaTestCatalog.java')], check=True)
    raw = subprocess.check_output([str(args.java_home / 'bin/java'), '-cp', str(runtime), 'JavaTestCatalog', str(args.java_root)], text=True)
    catalog = json.loads(raw)
    # 保留既有人工移植的完整场景；新增 AST 能力只接管尚未迁移的断言。
    manual_ids = set()
    for path in sorted((ROOT / 'compat').glob('manual*tests.json')):
        manifest = json.loads(path.read_text())
        manual_ids.update(entry['id'] for entry in manifest.get('cases', []))
        for group in manifest.get('groups', []):
            manual_ids.update(f"{group['method']}/{index}" for index in group['assertions'])
    catalog['cases'] = [case for case in catalog['cases'] if case['id'] not in manual_ids]
    for method in catalog['methods']:
        for assertion in method['assertions']:
            if assertion['id'] in manual_ids:
                assertion.pop('case', None)
                assertion['status'] = '人工等价迁移，待执行验收'
    catalog['catalog_tool_sha256'] = hashlib.sha256((ROOT / 'tools/JavaTestCatalog.java').read_bytes()).hexdigest()
    catalog['scope'] = {'included': ['core/src/test/**', 'cli/src/test/**'],
                        'separate_catalogs': [{'module': 'host-api', 'tool': 'tools/run_host_module_review.py',
                                               'reason': '通用宿主按 T03-06 逐方法验收，平台 UI 及设备业务按源代码裁定。'}]}
    destination = ROOT / 'compat/java-tests.json'
    destination.write_text(json.dumps(catalog, ensure_ascii=True, indent=2) + '\n')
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
    (ROOT / 'crates/scheme/tests/java_language.rs').write_text('\n'.join(lines) + '\n')
    exports = ['// 从 Java 冻结标准库声明生成。声明不代表实现已通过验收。',
               '#[cfg(test)]', '#[path = "standard_library_tests.rs"]', 'mod tests;',
               'pub(crate) const STANDARD: &[(&str, &[&str], &[&str])] = &[']
    for name, entry in catalog['standard_libraries'].items():
        exports.append('    (' + rust_string(name.replace('.', ' ')) + ', &[' + ', '.join(map(rust_string, entry['values'])) + '], &[' + ', '.join(map(rust_string, entry['syntax'])) + ']),')
    exports.append('];')
    (ROOT / 'crates/scheme/src/standard_libraries.rs').write_text('\n'.join(exports) + '\n')
    subprocess.run(['cargo', 'fmt', '--all'], cwd=ROOT, check=True)
    assertions = [a for method in catalog['methods'] for a in method['assertions']]
    summary = {'files': len(catalog['files']), 'test_methods': len(catalog['methods']),
               'assertions': len(assertions), 'generated_rust_assertions': len(catalog['cases']),
               'generated_input_samples': sum(len(c.get('samples', [c])) for c in catalog['cases']),
               'untranslated_assertions': sum('case' not in a for a in assertions)}
    (ROOT / 'docs/evidence/java-test-migration.json').write_text(json.dumps(summary, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps(summary, ensure_ascii=False))


if __name__ == '__main__':
    main()
