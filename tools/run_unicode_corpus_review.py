#!/usr/bin/env python3
"""仅在远端以Unicode15.1官方正规化语料及词边界语料验收公开VM。"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import urllib.request

from jvm_cli_artifacts import current_cli_identity, probe_classpath
from host_sdk_consumer import configure_consumer
from evidence_context import context
from run_update_regression import source_digests

ROOT = Path(__file__).resolve().parents[1]
CORPORA = {
    'NormalizationTest.txt': ('https://www.unicode.org/Public/15.1.0/ucd/NormalizationTest.txt',
                              '871238e37e3be0696ec2bd0891119a041b052da1a84485eda05a5438724b223e'),
    'WordBreakTest.txt': ('https://www.unicode.org/Public/15.1.0/ucd/auxiliary/WordBreakTest.txt',
                         '69506b2253b8defb1f15b1476397376285cfda3bafd9304ee50d48bbfa0a2ab4'),
}
JAVA = r'''
import com.ibm.icu.lang.UCharacter;
import com.ibm.icu.text.BreakIterator;
import com.ibm.icu.text.CaseMap;
import com.ibm.icu.text.RuleBasedBreakIterator;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.io.*;
import java.util.*;
public final class UnicodeCorpusOracle {
    static String hex(String text) {
        StringJoiner result = new StringJoiner(" ");
        text.codePoints().forEach(cp -> result.add(Integer.toHexString(cp)));
        return result.toString();
    }
    public static void main(String[] args) throws Exception {
        if (!UCharacter.getUnicodeVersion().toString().equals("15.1.0.0"))
            throw new IllegalStateException("Unicode 15.1 required");
        String rules = BreakIterator.getWordInstance(Locale.ROOT).toString();
        String old = "$MidLetter=[\\p{Word_Break=MidLetter}-[\\:\\uFE55\\uFF1A]];";
        if (!rules.contains(old)) throw new IllegalStateException("Pinned ICU rules changed");
        BreakIterator words = new RuleBasedBreakIterator(rules.replace(old,
            "$MidLetter=[\\p{Word_Break=MidLetter}];"));
        int rows = 0;
        try (BufferedWriter out = Files.newBufferedWriter(Path.of(args[1]), StandardCharsets.UTF_8)) {
            for (String line : Files.readAllLines(Path.of(args[0]), StandardCharsets.UTF_8)) {
                String body = line.split("#", 2)[0].trim();
                if (body.isEmpty()) continue;
                StringBuilder input = new StringBuilder();
                for (String token : body.split("\\s+"))
                    if (!token.equals("\u00f7") && !token.equals("\u00d7"))
                        input.appendCodePoint(Integer.parseInt(token, 16));
                String value = input.toString();
                String[] expected = {UCharacter.toUpperCase(Locale.ROOT, value),
                    UCharacter.toLowerCase(Locale.ROOT, value),
                    CaseMap.toTitle().adjustToCased().apply(Locale.ROOT, (BreakIterator) words.clone(), value),
                    UCharacter.foldCase(value, true)};
                for (int op = 0; op < 4; op++) {
                    out.write("word-" + rows + "\t" + (op + 4) + "\t" + hex(value) + "\t" + hex(expected[op]));
                    out.newLine();
                }
                rows++;
            }
        }
        System.out.println(rows);
    }
}
'''
RUST = r'''
use parrot_scheme_rust::Vm;
fn literal(text: &str) -> String {
    let mut result = String::from("\"");
    for cp in text.split_whitespace() {
        let scalar = u32::from_str_radix(cp, 16).unwrap();
        assert!(char::from_u32(scalar).is_some());
        result.push_str(&format!("\\x{scalar:X};"));
    }
    result.push('"');
    result
}
fn identities(input: &str) {
    let rows: Vec<_> = input.lines().collect();
    let mut vm = Vm::default();
    let mut failures = 0usize;
    let mut samples = Vec::new();
    for chunk in rows.chunks(256) {
        let text = literal(&chunk.join(" "));
        let source = format!(r#"(import (rnrs))
            (let loop ((xs (string->list {text})))
              (if (null? xs) #t
                (let ((s (string (car xs))))
                  (if (and (string=? (string-normalize-nfc s) s)
                           (string=? (string-normalize-nfd s) s)
                           (string=? (string-normalize-nfkc s) s)
                           (string=? (string-normalize-nfkd s) s))
                    (loop (cdr xs)) #f))))"#);
        if !matches!(vm.eval(&source), Ok(value) if value.values == ["#t"]) {
            for cp in chunk {
                for name in ["string-normalize-nfc", "string-normalize-nfd",
                             "string-normalize-nfkc", "string-normalize-nfkd"] {
                    let s = literal(cp);
                    let observed = vm.eval(&format!("(import (rnrs)) (string=? ({name} {s}) {s})"));
                    if !matches!(&observed, Ok(value) if value.values == ["#t"]) {
                        failures += 1;
                        if samples.len() < 16 { samples.push(format!("{cp}:{name}:{observed:?}")); }
                    }
                }
            }
            if failures == 0 { panic!("Identity batch failed but individual calls succeeded"); }
        }
        vm.collect_garbage();
    }
    println!("{{\"scalars\":{},\"checks\":{},\"failures\":{failures},\"samples\":{samples:?}}}", rows.len(), rows.len() * 4);
    if failures != 0 { std::process::exit(1); }
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input = std::fs::read_to_string(path).unwrap();
    if std::env::args().nth(2).as_deref() == Some("identity") {
        identities(&input);
        return;
    }
    let rows: Vec<_> = input.lines().collect();
    let names = ["string-normalize-nfc", "string-normalize-nfd", "string-normalize-nfkc",
        "string-normalize-nfkd", "string-upcase", "string-downcase", "string-titlecase", "string-foldcase"];
    let mut vm = Vm::default();
    let mut counts = [0usize; 8];
    let mut failures = 0usize;
    let mut samples = Vec::new();
    for chunk in rows.chunks(64) {
        let mut expressions = Vec::new();
        for line in chunk {
            let fields: Vec<_> = line.split('\t').collect();
            assert_eq!(fields.len(), 4);
            let op: usize = fields[1].parse().unwrap();
            counts[op] += 1;
            expressions.push(format!("(string=? ({} {}) {})", names[op], literal(fields[2]), literal(fields[3])));
        }
        let source = format!("(import (rnrs)) (list {})", expressions.join(" "));
        let expected = format!("({})", vec!["#t"; chunk.len()].join(" "));
        match vm.eval(&source) {
            Ok(actual) if actual.values == [expected] => {},
            result => {
                for (line, expression) in chunk.iter().zip(&expressions) {
                    let observed = vm.eval(&format!("(import (rnrs)) {expression}"));
                    if !matches!(&observed, Ok(value) if value.values == ["#t"]) {
                        failures += 1;
                        if samples.len() < 16 { samples.push(format!("{line}: {observed:?}")); }
                    }
                }
                if samples.is_empty() { panic!("Batch result disagrees with individual evaluation: {result:?}"); }
            }
        }
        vm.collect_garbage();
    }
    println!("{{\"checks\":{},\"by_operation\":{counts:?},\"failures\":{failures},\"samples\":{samples:?}}}", rows.len());
    if failures != 0 { std::process::exit(1); }
}
'''


def main():
    if ROOT != (Path.home() / 'parrot/lang/scheme'):
        raise SystemExit('只允许在指定远端执行')
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', required=True, type=Path)
    parser.add_argument('--complete-normalization', action='store_true',
                        help='补测官方Part1未列出的全部合法标量的四种正规化恒等关系')
    args = parser.parse_args()
    target = (ROOT / args.report).resolve()
    target.relative_to(ROOT / 'docs/evidence')
    if target.exists():
        raise SystemExit('拒绝覆盖报告')
    output = ROOT / '.env/unicode-corpus-review' / target.stem
    output.mkdir(parents=True, exist_ok=False)
    before = source_digests()
    for name, (url, expected) in CORPORA.items():
        with urllib.request.urlopen(url, timeout=60) as response:
            raw = response.read()
        if hashlib.sha256(raw).hexdigest() != expected:
            raise ValueError('官方语料摘要不匹配: ' + name)
        (output / name).write_bytes(raw)
    normalized = []
    normalization_rows = 0
    part = None
    part1 = set()
    for number, line in enumerate((output / 'NormalizationTest.txt').read_text().splitlines(), 1):
        body = line.split('#', 1)[0].strip()
        if body.startswith('@'):
            part = body.split(';', 1)[0]
            continue
        if not body:
            continue
        columns = [column.strip() for column in body.split(';')[:5]]
        if part == '@Part1':
            scalar = columns[0].split()
            if len(scalar) != 1:
                raise ValueError('官方Part1第一列必须是单码点')
            part1.add(int(scalar[0], 16))
        # Unicode官方五列与四种正规化的20个不变量。
        for op, expected_columns in enumerate([[1, 1, 1, 3, 3], [2, 2, 2, 4, 4], [3] * 5, [4] * 5]):
            for column, expected_column in enumerate(expected_columns):
                normalized.append(f'normal-{number}-{column}\t{op}\t{columns[column]}\t{columns[expected_column]}\n')
        normalization_rows += 1
    normalization_input = output / 'normalization.tsv'
    normalization_input.write_text(''.join(normalized))
    identities = output / 'normalization-identities.txt'
    identity_scalars = 0
    if args.complete_normalization:
        if not part1 or not all(0 <= cp <= 0x10ffff and not 0xd800 <= cp <= 0xdfff for cp in part1):
            raise ValueError('官方Part1标量集合无效')
        with identities.open('x') as stream:
            for cp in range(0x110000):
                if not 0xd800 <= cp <= 0xdfff and cp not in part1:
                    stream.write(f'{cp:X}\n')
                    identity_scalars += 1
        if identity_scalars + len(part1) != 1112064:
            raise ValueError('合法标量覆盖不完整')
    (output / 'src').mkdir()
    (output / 'src/main.rs').write_text(RUST)
    (output / 'UnicodeCorpusOracle.java').write_text(JAVA)
    (output / 'Cargo.toml').write_text(
        '[package]\nname="scheme-unicode-corpus-review"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[dependencies]\nparrot-scheme-rust={path="' + str(ROOT / 'crates/scheme') + '"}\n')
    configure_consumer(ROOT, output)
    reference = current_cli_identity(ROOT)
    classpath = probe_classpath(ROOT, reference)
    words = output / 'words.tsv'
    manifest = str(output / 'Cargo.toml')
    steps = []
    commands = [
        ['javac', '--release', '11', '-encoding', 'UTF-8', '-cp', classpath, '-d', str(output), str(output / 'UnicodeCorpusOracle.java')],
        ['java', '-cp', str(output) + ':' + classpath, 'UnicodeCorpusOracle', str(output / 'WordBreakTest.txt'), str(words)],
        ['cargo', 'generate-lockfile', '--offline', '--manifest-path', manifest],
        ['cargo', 'build', '--release', '--offline', '--locked', '--manifest-path', manifest],
        [str(ROOT / '.env/target/release/scheme-unicode-corpus-review'), str(normalization_input)],
        [str(ROOT / '.env/target/release/scheme-unicode-corpus-review'), str(words)],
    ]
    if args.complete_normalization:
        commands.append([str(ROOT / '.env/target/release/scheme-unicode-corpus-review'), str(identities), 'identity'])
    for command in commands:
        try:
            run = subprocess.run(command, cwd=output, capture_output=True, text=True, timeout=3600)
            step = {'command': command, 'exit_code': run.returncode, 'stdout': run.stdout, 'stderr': run.stderr}
        except subprocess.TimeoutExpired as error:
            step = {'command': command, 'exit_code': 124, 'timeout': str(error)}
        steps.append(step)
        print('阶段', len(steps), '/', len(commands), '退出码', step['exit_code'], flush=True)
        if step['exit_code'] != 0:
            break
    observations = [json.loads(step['stdout']) for step in steps[4:] if step.get('stdout', '').startswith('{')]
    unchanged = before == source_digests() and reference == current_cli_identity(ROOT)
    success = (len(steps) == len(commands) and all(step['exit_code'] == 0 for step in steps) and unchanged
               and normalization_rows == 19074 and steps[1]['stdout'].strip() == '1826'
               and len(observations) == (3 if args.complete_normalization else 2)
               and observations[0]['checks'] == 381480 and observations[1]['checks'] == 7304)
    if args.complete_normalization:
        success = (success and observations[-1].get('scalars') == identity_scalars
                   and observations[-1].get('checks') == identity_scalars * 4
                   and observations[-1].get('failures') == 0)
    report = {'schema_version': 1, 'success': success, 'tests': 2, 'observations': observations,
              'normalization_rows': normalization_rows, 'steps': steps, 'source_digests': before,
              'complete_normalization': args.complete_normalization,
              'normalization_part1_scalars': len(part1), 'identity_scalars': identity_scalars,
              'source_unchanged': unchanged, 'execution': context(), 'jvm_reference': reference,
              'corpora': {name: {'url': url, 'sha256': digest} for name, (url, digest) in CORPORA.items()},
              'probe_sha256': {'java': hashlib.sha256(JAVA.encode()).hexdigest(), 'rust': hashlib.sha256(RUST.encode()).hexdigest()},
              'scope': '公开Rust VM执行Unicode15.1官方NormalizationTest全部19074行20不变量（381480次比较）；WordBreakTest全部1826行四种转换（7304次比较）以固定ICU74.2默认MidLetter规则为预期。正规化预期独立于ICU；词边界语料不等于独立分词预期，不覆盖全部大小写上下文。'
                       + ('已补测Part1未列出全部合法标量的四种正规化恒等关系，包含未分配及非字符码点；不含非法代理码点。'
                          if args.complete_normalization else '本批次未补测Part1外标量恒等关系。')}
    with target.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['success', 'observations', 'source_unchanged']}, ensure_ascii=False))
    return 0 if success else 1


if __name__ == '__main__':
    raise SystemExit(main())
