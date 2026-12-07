#!/usr/bin/env python3
"""远端对照冻结JVM与Rust的增量输入分类，保留未完成和立即错误的区别。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity
from evidence_context import context
from host_sdk_consumer import configure_consumer
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
JAVA = r'''
import java.nio.file.*;
import parrot.lang.scheme.Reader;
import parrot.lang.scheme.Source;
public final class InputStatusReview {
    public static void main(String[] files) throws Exception {
        for (String file : files) {
            String result;
            try {
                result = new Reader(file, Files.readString(Path.of(file))).readAll().isEmpty()
                    ? "empty" : "complete";
            } catch (Source.Error error) {
                result = error.incomplete ? "incomplete" : "error:" + error.code;
            }
            System.out.println(result);
        }
    }
}
'''
RUST = r'''
use parrot_scheme_rust::{InputStatus, Vm};
fn main() {
    let mut vm = Vm::default();
    for file in std::env::args().skip(1) {
        let source = std::fs::read_to_string(&file).unwrap();
        let status = match vm.inspect_input(&file, &source) {
            Ok(InputStatus::Empty) => "empty".to_owned(),
            Ok(InputStatus::Complete) => "complete".to_owned(),
            Ok(InputStatus::Incomplete) => "incomplete".to_owned(),
            Err(error) => format!("error:{}", error.kind.code()),
        };
        println!("{status}");
        assert_eq!(vm.inspect_input("recovery.ss", "42").unwrap(), InputStatus::Complete);
    }
}
'''


def cases():
    result = [
        ('empty', '', 'empty'), ('line-comment', '; only', 'empty'),
        ('datum-comment-complete', '#;42', 'empty'),
        ('complete', '42', 'complete'), ('open-list', '(', 'incomplete'),
        ('mismatch', '(]', 'error:reader'), ('open-comment', '#|', 'incomplete'),
        ('missing-comment-datum', '#;', 'incomplete'),
        ('missing-character', '#\\', 'incomplete'),
        ('invalid-character', '#\\x+41', 'error:reader'),
        ('string-open', '"', 'incomplete'),
        ('string-backslash', '"\\', 'incomplete'),
        ('string-hex-empty-open', '"\\x', 'incomplete'),
        ('string-hex-digits-open', '"\\x41', 'incomplete'),
        ('string-hex-invalid-open', '"\\xg', 'error:reader'),
        ('string-hex-invalid-closed', '"\\xg;', 'error:reader'),
        ('string-hex-empty-closed', '"\\x;', 'error:reader'),
        ('string-hex-scalar-open', '"\\x110000', 'error:reader'),
        ('string-hex-scalar-closed', '"\\x110000;', 'error:reader'),
        ('string-hex-scalar-complete', '"\\x41;"', 'complete'),
        ('identifier-backslash', '\\', 'incomplete'),
        ('identifier-hex-open', '\\x', 'incomplete'),
        ('identifier-hex-digits-open', '\\x41', 'incomplete'),
        ('identifier-hex-invalid-open', '\\xg', 'error:reader'),
        ('identifier-hex-invalid-prefix', '\\X', 'error:reader'),
        ('identifier-hex-empty-closed', '\\x;', 'error:reader'),
        ('identifier-hex-complete', '\\x41;', 'complete'),
        ('identifier-inline-open', 'a\\x41', 'incomplete'),
        ('identifier-inline-invalid', 'a\\xg', 'error:reader'),
    ]
    for name, digit in [('fullwidth-letter', '\uff21'), ('fullwidth-digit', '\uff11'),
                        ('arabic-digit', '\u0661'), ('supplementary-digit', '\U0001d7ce')]:
        result.append((name + '-open', '\\x' + digit, 'error:reader'))
        result.append((name + '-closed', '\\x' + digit + ';', 'error:reader'))
    result.append(('invalid-scalar-before-long-token', '\\x110000;' + 'a' * 65536, 'error:reader'))
    result.extend([
        ('initial-long-zero-escape', '\\x' + '0' * 65536 + '41;', 'error:restriction'),
        ('subsequent-long-zero-escape', 'a\\x' + '0' * 65536 + '41;', 'error:restriction'),
        ('initial-long-fullwidth-digits', '\\x' + '\uff11' * 22000 + ';', 'error:reader'),
        ('subsequent-long-fullwidth-digits', 'a\\x' + '\uff11' * 22000 + ';', 'error:reader'),
        ('initial-long-supplementary-digits', '\\x' + '\U0001d7ce' * 22000 + ';', 'error:reader'),
        ('subsequent-long-supplementary-digits', 'a\\x' + '\U0001d7ce' * 22000 + ';', 'error:reader'),
    ])
    for index, ending in enumerate(['\n', '\r', '\r\n', '\x85', '\r\x85', '\u2028']):
        result.append((f'continuation-open-{index}', '"a\\ \t' + ending + ' ', 'incomplete'))
        result.append((f'continuation-complete-{index}', '"a\\ \t' + ending + ' b"', 'complete'))
    result.append(('continuation-missing-ending', '"a\\ ', 'error:reader'))
    for prefix in ["'", '`', ',', ',@', "#'", '#`', '#,', '#,@']:
        result.append(('abbreviation-' + str(len(result)), prefix, 'incomplete'))
    return result


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/input-status-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    (output / 'src').mkdir()
    (output / 'src/main.rs').write_text(RUST)
    (output / 'InputStatusReview.java').write_text(JAVA)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-input-status-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    sources = source_digests()
    configure_consumer(ROOT, output)
    reference = current_cli_identity(ROOT)
    classpath = str(ROOT / reference['java_jar'])
    steps = []

    def run(command):
        try:
            process = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=300)
            step = {'command': command, 'exit_code': process.returncode,
                    'stdout': process.stdout, 'stderr': process.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timed_out': True,
                    'stdout': str(error.stdout or ''), 'stderr': str(error.stderr or '')}
        steps.append(step)
        return step

    manifest = str(output / 'Cargo.toml')
    built = [run(['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath,
                  '-d', str(output), str(output / 'InputStatusReview.java')]),
             run(['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest]),
             run(['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest])]
    planned = cases()
    results = []
    if all(step['exit_code'] == 0 for step in built):
        paths = []
        for index, (_, source, _) in enumerate(planned):
            path = output / f'case-{index}.ss'
            path.write_text(source)
            paths.append(str(path))
        observations = {}
        for name, command in [
            ('java', ['java', '-cp', str(output) + ':' + classpath, 'InputStatusReview']),
            ('rust', [str(ROOT / '.env/target/release/scheme-input-status-review')]),
        ]:
            step = run(command + paths)
            observations[name] = step['stdout'].splitlines() if step['exit_code'] == 0 else []
        for index, (name, source, expected) in enumerate(planned):
            actual = {key: values[index] if index < len(values) else None
                      for key, values in observations.items()}
            results.append({'name': name, 'source': source, 'expected': expected,
                            'observed': actual, 'passed': all(value == expected for value in actual.values())})
    unchanged = sources == source_digests() and reference == current_cli_identity(ROOT)
    passed = sum(case['passed'] for case in results)
    report = {'schema_version': 1, 'success': len(results) == len(planned) == passed and unchanged,
              'tests': len(planned), 'passed': passed, 'cases': results, 'steps': steps,
              'source_digests': sources, 'source_unchanged': unchanged, 'execution': context(),
              'java_probe_sha256': hashlib.sha256(JAVA.encode()).hexdigest(),
              **reference,
              'rust_probe_sha256': hashlib.sha256(RUST.encode()).hexdigest(),
              'scope': '冻结JVM Reader与Rust inspect_input的有限EOF/转义/缩写状态矩阵，逐输入预期及失败后恢复；不代替完整Reader或REPL验收。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'source_unchanged']}))
    for case in results:
        if not case['passed']:
            print(json.dumps({key: value for key, value in case.items() if key != 'source'},
                             ensure_ascii=False))
    return 0 if report['success'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
