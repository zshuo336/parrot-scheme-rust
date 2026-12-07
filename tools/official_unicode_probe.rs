// 在语言源码的独立测试副本中调用正式 Reader 与 Unicode 原语。
use crate::{
    Vm,
    heap::{Object, Value},
    primitives::Action,
};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

const SCALARS: usize = 1_112_064;
const CASING: [&str; 4] = [
    "string-upcase",
    "string-downcase",
    "string-titlecase",
    "string-foldcase",
];
const NORMAL: [&str; 4] = [
    "string-normalize-nfc",
    "string-normalize-nfd",
    "string-normalize-nfkc",
    "string-normalize-nfkd",
];

fn path(name: &str) -> PathBuf {
    PathBuf::from(env::var_os("SCHEME_UCD_INPUTS").unwrap()).join(name)
}
fn u32_be(bytes: &mut &[u8]) -> u32 {
    let (value, rest) = bytes.split_at(4);
    *bytes = rest;
    u32::from_be_bytes(value.try_into().unwrap())
}
fn byte(bytes: &mut &[u8]) -> u8 {
    let (first, rest) = bytes.split_first().unwrap();
    *bytes = rest;
    *first
}
fn text<'a>(bytes: &mut &'a [u8]) -> &'a str {
    let length = u32_be(bytes) as usize;
    assert!(length <= 4096);
    let (value, rest) = bytes.split_at(length);
    *bytes = rest;
    std::str::from_utf8(value).unwrap()
}
fn scalars() -> impl Iterator<Item = char> {
    (0..=0x10ffff).filter_map(char::from_u32)
}
fn property(vm: &mut Vm, name: &str, arg: Value) -> Value {
    let Action::Return(mut values) = crate::unicode::call(vm, name, vec![arg]).unwrap() else {
        panic!("Unicode primitive did not return: {name}")
    };
    assert_eq!(values.len(), 1);
    values.pop().unwrap()
}

struct Strings {
    vm: Vm,
    checks: usize,
}
impl Strings {
    fn new() -> Self {
        Self {
            vm: Vm::default(),
            checks: 0,
        }
    }
    fn check(&mut self, operation: &str, input: &str, expected: &str) {
        if self.checks % 512 == 0 {
            self.vm.try_collect_garbage().unwrap();
        }
        let arg = self
            .vm
            .heap
            .alloc(Object::String(input.chars().collect(), false))
            .unwrap();
        let result = property(&mut self.vm, operation, arg);
        let Object::String(value, _) = self.vm.heap.get(&result).unwrap() else {
            panic!("{operation}")
        };
        assert!(
            value.iter().copied().eq(expected.chars()),
            "{operation} {input:?} expected {expected:?}, got {value:?}"
        );
        self.checks += 1;
    }
}

#[test]
fn scalar_properties() {
    const CATEGORIES: &str =
        "Cn Lu Ll Lt Lm Lo Mn Mc Me Nd Nl No Pc Pd Ps Pe Pi Pf Po Sm Sc Sk So Zs Zl Zp Cc Cf Cs Co";
    let categories: Vec<_> = CATEGORIES.split_whitespace().collect();
    let raw = fs::read(path("scalars.bin")).unwrap();
    let mut input = raw.as_slice();
    assert_eq!(u32_be(&mut input), 0x50535531);
    assert_eq!(u32_be(&mut input) as usize, SCALARS);
    let mut vm = Vm::default();
    let mut checks = 0;
    for scalar in scalars() {
        let category = byte(&mut input) as usize;
        let flags = u16::from_be_bytes([byte(&mut input), byte(&mut input)]);
        assert_eq!(flags >> 9, 0);
        for (i, found) in [
            crate::reader::initial(scalar),
            crate::reader::subsequent(scalar),
            crate::unicode::whitespace(scalar),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(found, flags & (1 << i) != 0, "{scalar:?} reader flag {i}");
            checks += 1;
        }
        for (i, op) in [
            "char-whitespace?",
            "char-alphabetic?",
            "char-numeric?",
            "char-upper-case?",
            "char-lower-case?",
            "char-title-case?",
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                property(&mut vm, op, Value::Character(scalar)),
                Value::Boolean(flags & (8 << i) != 0),
                "{scalar:?} {op}"
            );
            checks += 1;
        }
        let Value::Symbol(symbol) =
            property(&mut vm, "char-general-category", Value::Character(scalar))
        else {
            panic!()
        };
        assert_eq!(&*symbol, categories[category], "{scalar:?}");
        checks += 1;
        for op in [
            "char-upcase",
            "char-downcase",
            "char-titlecase",
            "char-foldcase",
        ] {
            let expected = char::from_u32(u32_be(&mut input)).unwrap();
            assert_eq!(
                property(&mut vm, op, Value::Character(scalar)),
                Value::Character(expected),
                "{scalar:?} {op}"
            );
            checks += 1;
        }
    }
    assert!(input.is_empty());
    println!("\nunicode-scalars: {SCALARS} scalars, {checks} checks, 0 mismatches");
}

#[test]
fn full_casing() {
    let raw = fs::read(path("casing.bin")).unwrap();
    let mut input = raw.as_slice();
    assert_eq!(u32_be(&mut input), 0x50534331);
    assert_eq!(u32_be(&mut input) as usize, SCALARS);
    let mut overrides = BTreeMap::new();
    for _ in 0..u32_be(&mut input) {
        let cp = char::from_u32(u32_be(&mut input)).unwrap();
        let mapping: [&str; 4] = std::array::from_fn(|_| text(&mut input));
        assert!(overrides.insert(cp, mapping).is_none());
    }
    let mut run = Strings::new();
    for cp in scalars() {
        let mut buf = [0u8; 4];
        let character = cp.encode_utf8(&mut buf);
        for (i, op) in CASING.iter().enumerate() {
            run.check(
                op,
                character,
                overrides.get(&cp).map_or(&*character, |m| m[i]),
            );
        }
    }
    let contexts = u32_be(&mut input);
    for _ in 0..contexts {
        let op = CASING[byte(&mut input) as usize];
        run.check(op, text(&mut input), text(&mut input));
    }
    assert!(input.is_empty());
    println!(
        "\nunicode-casing: {SCALARS} singleton strings, {contexts} contexts, {} checks, 0 mismatches",
        run.checks
    );
}

#[test]
fn word_boundaries() {
    let raw = fs::read(path("words.bin")).unwrap();
    let mut input = raw.as_slice();
    assert_eq!(u32_be(&mut input), 0x50535731);
    let mut run = Strings::new();
    for _ in 0..u32_be(&mut input) {
        assert!(u32_be(&mut input) > 0);
        let op = CASING[byte(&mut input) as usize];
        run.check(op, text(&mut input), text(&mut input));
    }
    assert!(input.is_empty());
    println!("\nunicode-words: {} checks, 0 mismatches", run.checks);
}

#[test]
fn normalization() {
    const TARGETS: [[usize; 5]; 4] = [
        [1, 1, 1, 3, 3],
        [2, 2, 2, 4, 4],
        [3, 3, 3, 3, 3],
        [4, 4, 4, 4, 4],
    ];
    let data = fs::read_to_string(path("NormalizationTest.txt")).unwrap();
    assert_eq!(data.lines().next(), Some("# NormalizationTest-15.1.0.txt"));
    let mut run = Strings::new();
    let mut in_part_one = vec![false; 0x110000];
    let mut section = "";
    let mut rows = 0;
    for line in data.lines() {
        let content = line.split('#').next().unwrap().trim();
        if content.is_empty() {
            continue;
        }
        if content.starts_with("@Part") {
            section = content;
            continue;
        }
        let columns: Vec<String> = content
            .strip_suffix(';')
            .unwrap()
            .split(';')
            .map(|column| {
                column
                    .split_whitespace()
                    .map(|s| char::from_u32(u32::from_str_radix(s, 16).unwrap()).unwrap())
                    .collect()
            })
            .collect();
        assert_eq!(columns.len(), 5);
        if section == "@Part1" {
            assert_eq!(columns[0].chars().count(), 1);
            in_part_one[columns[0].chars().next().unwrap() as usize] = true;
        }
        for (i, op) in NORMAL.iter().enumerate() {
            for (j, arg) in columns.iter().enumerate() {
                run.check(op, arg, &columns[TARGETS[i][j]]);
            }
        }
        rows += 1;
    }
    let raw = fs::read(path("scalars.bin")).unwrap();
    let mut records = raw.as_slice();
    assert_eq!(u32_be(&mut records), 0x50535531);
    assert_eq!(u32_be(&mut records) as usize, SCALARS);
    assert_eq!(records.len(), SCALARS * 19);
    let mut untouched = 0;
    for (cp, row) in scalars().zip(records.chunks_exact(19)) {
        if row[0] != 0 && !in_part_one[cp as usize] {
            let mut buf = [0u8; 4];
            let ch = cp.encode_utf8(&mut buf);
            for op in NORMAL {
                run.check(op, ch, ch);
            }
            untouched += 1;
        }
    }
    println!(
        "\nunicode-normalization: {rows} rows, {untouched} assigned scalars outside Part1, {} checks, 0 mismatches",
        run.checks
    );
}
