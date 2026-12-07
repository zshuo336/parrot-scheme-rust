#!/usr/bin/env python3
"""远端用固定ICU独立文法预期遍历全部Unicode标量的源码词法分类。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from jvm_cli_artifacts import current_cli_identity, probe_classpath
from host_sdk_consumer import configure_consumer
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
JAVA = r'''
import com.ibm.icu.lang.UCharacter;
import com.ibm.icu.lang.UCharacterCategory;
import java.nio.file.*;
public final class UnicodeLexicalOracle {
    static boolean initial(int cp) {
        if (cp < 128) return cp >= 'a' && cp <= 'z' || cp >= 'A' && cp <= 'Z'
            || "!$%&*/:<=>?^_~".indexOf(cp) >= 0;
        switch (UCharacter.getType(cp)) {
            case UCharacterCategory.UPPERCASE_LETTER:
            case UCharacterCategory.LOWERCASE_LETTER:
            case UCharacterCategory.TITLECASE_LETTER:
            case UCharacterCategory.MODIFIER_LETTER:
            case UCharacterCategory.OTHER_LETTER:
            case UCharacterCategory.NON_SPACING_MARK:
            case UCharacterCategory.LETTER_NUMBER:
            case UCharacterCategory.OTHER_NUMBER:
            case UCharacterCategory.DASH_PUNCTUATION:
            case UCharacterCategory.CONNECTOR_PUNCTUATION:
            case UCharacterCategory.OTHER_PUNCTUATION:
            case UCharacterCategory.CURRENCY_SYMBOL:
            case UCharacterCategory.MATH_SYMBOL:
            case UCharacterCategory.MODIFIER_SYMBOL:
            case UCharacterCategory.OTHER_SYMBOL:
            case UCharacterCategory.PRIVATE_USE: return true;
            default: return false;
        }
    }
    public static void main(String[] args) throws Exception {
        if (!UCharacter.getUnicodeVersion().toString().equals("15.1.0.0"))
            throw new IllegalStateException("Expected frozen Unicode 15.1");
        byte[] expected = new byte[0x110000];
        int scalars = 0;
        for (int cp = 0; cp < expected.length; cp++) {
            if (cp >= 0xd800 && cp <= 0xdfff) { expected[cp] = (byte) 128; continue; }
            int category = UCharacter.getType(cp);
            boolean whitespace = cp >= 9 && cp <= 13 || cp == 0x85
                || category == UCharacterCategory.SPACE_SEPARATOR
                || category == UCharacterCategory.LINE_SEPARATOR
                || category == UCharacterCategory.PARAGRAPH_SEPARATOR;
            boolean first = initial(cp);
            boolean later = first || cp >= '0' && cp <= '9' || "+-.@".indexOf(cp) >= 0
                || category == UCharacterCategory.DECIMAL_DIGIT_NUMBER
                || category == UCharacterCategory.COMBINING_SPACING_MARK
                || category == UCharacterCategory.ENCLOSING_MARK;
            expected[cp] = (byte) ((whitespace ? 1 : 0) | (first ? 2 : 0) | (later ? 4 : 0));
            scalars++;
        }
        Files.write(Path.of(args[0]), expected);
        System.out.println(scalars);
    }
}
'''
RUST = r'''
use parrot_scheme_rust::{read, Datum, ErrorKind, Limits};
fn main() {
    let expected = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    assert_eq!(expected.len(), 0x110000);
    let limits = Limits::default();
    let mut tested = 0u64;
    let mut accepted = [0u64; 3];
    let mut failed = [0u64; 3];
    let mut unexpected_errors = 0u64;
    let mut samples = Vec::new();
    for (cp, &mask) in expected.iter().enumerate() {
        let Some(c) = char::from_u32(cp as u32) else {
            assert_eq!(mask, 128);
            continue;
        };
        tested += 1;
        for (index, text) in [format!("({c})"), format!("{c}abc"), format!("a{c}z")]
            .into_iter().enumerate()
        {
            let actual = match read(&text, &limits) {
                Ok(forms) if forms.len() == 1 => match (&forms[0], index) {
                    (Datum::List(items, None), 0) => items.is_empty(),
                    (Datum::Symbol(name), 1 | 2) => name == &text,
                    _ => false,
                },
                Err(error) if error.kind != ErrorKind::Reader => {
                    unexpected_errors += 1;
                    if samples.len() < 32 {
                        samples.push(format!("U+{cp:06X}:mode={index}:error={:?}", error.kind));
                    }
                    false
                }
                _ => false,
            };
            accepted[index] += u64::from(actual);
            if actual != (mask & (1 << index) != 0) {
                failed[index] += 1;
                if samples.len() < 32 {
                    samples.push(format!("U+{cp:06X}:mode={index}:expected={mask}:actual={actual}"));
                }
            }
        }
    }
    println!("{{\"scalars\":{tested},\"accepted\":{accepted:?},\"mismatches\":{failed:?},\"unexpected_errors\":{unexpected_errors},\"samples\":{samples:?}}}");
    if tested != 1_112_064 || failed != [0; 3] || unexpected_errors != 0 {
        std::process::exit(1);
    }
}
'''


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
    output = ROOT / '.env/unicode-lexical-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    (output / 'src').mkdir()
    (output / 'src/main.rs').write_text(RUST)
    (output / 'UnicodeLexicalOracle.java').write_text(JAVA)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-unicode-lexical-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    before = source_digests()
    configure_consumer(ROOT, output)
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    steps = []
    manifest = str(output / 'Cargo.toml')
    oracle = output / 'expected.bin'
    for command in [
        ['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath,
         '-d', str(output), str(output / 'UnicodeLexicalOracle.java')],
        ['java', '-cp', str(output) + ':' + classpath, 'UnicodeLexicalOracle', str(oracle)],
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
        [str(ROOT / '.env/target/release/scheme-unicode-lexical-review'), str(oracle)],
    ]:
        try:
            run = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=600)
            step = {'command': command, 'exit_code': run.returncode,
                    'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error)}
        steps.append(step)
        if step['exit_code'] != 0:
            break
    observations = {}
    if len(steps) == 5 and steps[-1].get('stdout'):
        observations = json.loads(steps[-1]['stdout'])
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    passed = (len(steps) == 5 and all(step['exit_code'] == 0 for step in steps)
              and observations.get('scalars') == 1_112_064 and unchanged)
    report = {'schema_version': 1, 'success': passed, 'tests': 3,
              'passed': 3 if passed else 0, 'observations': observations, 'steps': steps,
              'source_digests': before, 'source_unchanged': unchanged, 'execution': context(),
              'jvm_reference': reference,
              'oracle_sha256': hashlib.sha256(oracle.read_bytes()).hexdigest() if oracle.exists() else None,
              'java_probe_sha256': hashlib.sha256(JAVA.encode()).hexdigest(),
              'rust_probe_sha256': hashlib.sha256(RUST.encode()).hexdigest(),
              'scope': '固定ICU15.1独立分类全部1112064个Unicode标量，对公开源码Reader逐标量验证空白、标识符首字符及后续字符三组分类，共3336192次解析；不证明完整端口、组合标识符或整个R6RS语义。'}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'tests', 'passed', 'observations', 'source_unchanged']},
                     ensure_ascii=False))
    return 0 if passed else 1


if __name__ == '__main__':
    raise SystemExit(main())
