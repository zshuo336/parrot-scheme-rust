use crate::{
    Error, ErrorKind, Result,
    heap::{Object, Value},
    vm::Vm,
};
use alloc::vec::Vec;
use core::cmp::Ordering;

pub(crate) const NAMES: &[&str] = &[
    "char-upcase",
    "char-downcase",
    "char-titlecase",
    "char-foldcase",
    "char-alphabetic?",
    "char-numeric?",
    "char-whitespace?",
    "char-upper-case?",
    "char-lower-case?",
    "char-title-case?",
    "char-general-category",
    "string-upcase",
    "string-downcase",
    "string-titlecase",
    "string-foldcase",
    "string-normalize-nfd",
    "string-normalize-nfkd",
    "string-normalize-nfc",
    "string-normalize-nfkc",
    "char-ci=?",
    "char-ci<?",
    "char-ci>?",
    "char-ci<=?",
    "char-ci>=?",
    "string-ci=?",
    "string-ci<?",
    "string-ci>?",
    "string-ci<=?",
    "string-ci>=?",
];
const DATA: &[u8] = include_bytes!("unicode-15.1.bin");
const SCALAR_LIMIT: usize = 1_048_576;
fn word(offset: usize) -> u32 {
    u32::from_be_bytes(
        DATA[offset..offset + 4]
            .try_into()
            .expect("checked Unicode table"),
    )
}
fn section(index: usize) -> (usize, usize) {
    let widths = [12, 20, 28, 12];
    let mut offset = 20;
    for (i, width) in widths.iter().enumerate().take(index) {
        offset += word(4 + i * 4) as usize * width;
    }
    (
        offset,
        if index < 4 {
            word(4 + index * 4) as usize
        } else {
            0
        },
    )
}
fn search(section_index: usize, width: usize, key: u32) -> Option<usize> {
    let (base, count) = section(section_index);
    let mut lo = 0;
    let mut hi = count;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match word(base + mid * width).cmp(&key) {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal => return Some(base + mid * width),
        }
    }
    None
}
fn properties(c: char) -> u32 {
    let (base, count) = section(0);
    let cp = c as u32;
    let mut lo = 0;
    let mut hi = count;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let at = base + mid * 12;
        if cp < word(at) {
            hi = mid;
        } else if cp > word(at + 4) {
            lo = mid + 1;
        } else {
            return word(at + 8);
        }
    }
    0
}
pub(crate) fn category(c: char) -> u32 {
    properties(c) >> 8 & 255
}
pub(crate) fn whitespace(c: char) -> bool {
    properties(c) & 2 != 0
}
fn simple(c: char, operation: usize) -> char {
    search(1, 20, c as u32)
        .map(|at| char::from_u32(word(at + 4 + operation * 4)).expect("Unicode scalar mapping"))
        .unwrap_or(c)
}
fn full(c: char, operation: usize, out: &mut Vec<char>) {
    if let Some(at) = search(2, 28, c as u32) {
        let offset = word(at + 4 + operation * 4) as usize;
        if offset != 0 {
            let start = section(4).0 + offset;
            let length = DATA[start..]
                .iter()
                .position(|b| *b == 0)
                .expect("Unicode string terminator");
            out.extend(
                core::str::from_utf8(&DATA[start..start + length])
                    .expect("Unicode UTF-8 table")
                    .chars(),
            );
            return;
        }
    }
    out.push(c);
}
fn assertion(message: &str) -> Error {
    Error::new(ErrorKind::Assertion, message)
}
fn string(vm: &Vm, value: &Value) -> Result<Vec<char>> {
    match vm.heap.get(value)? {
        Object::String(s, _) if s.len() <= SCALAR_LIMIT => Ok(s.clone()),
        Object::String(..) => Err(Error::new(
            ErrorKind::Resource,
            "Unicode input size limit exceeded",
        )),
        _ => Err(assertion("Expected string")),
    }
}
fn character(v: &Value) -> Result<char> {
    if let Value::Character(c) = v {
        Ok(*c)
    } else {
        Err(assertion("Expected character"))
    }
}
fn final_sigma(input: &[char], index: usize) -> bool {
    let before = input[..index]
        .iter()
        .rev()
        .find(|c| properties(**c) & 32 == 0)
        .is_some_and(|c| properties(*c) & 16 != 0);
    let after = input[index + 1..]
        .iter()
        .find(|c| properties(**c) & 32 == 0)
        .is_some_and(|c| properties(*c) & 16 != 0);
    before && !after
}
pub(crate) fn fold(input: &[char]) -> Vec<char> {
    let mut out = Vec::new();
    for &c in input {
        full(c, 3, &mut out);
    }
    out
}
fn wb(c: char) -> u32 {
    properties(c) >> 24
}
fn ignored(c: char) -> bool {
    matches!(wb(c), 2 | 9 | 21)
}
fn letter(class: u32) -> bool {
    matches!(class, 1 | 14)
}
fn mid_letter(class: u32) -> bool {
    matches!(class, 4 | 11 | 15)
}
fn mid_numeric(class: u32) -> bool {
    matches!(class, 5 | 11 | 15)
}
fn word_boundary(input: &[char], index: usize) -> bool {
    if index == 0 {
        return true;
    }
    let (a, b) = (wb(input[index - 1]), wb(input[index]));
    if a == 8 && b == 10 {
        return false;
    }
    if matches!(a, 8 | 10 | 12) || matches!(b, 8 | 10 | 12) {
        return true;
    }
    if a == 21 && properties(input[index]) & 64 != 0 || a == 22 && b == 22 {
        return false;
    }
    if ignored(input[index]) {
        return false;
    }
    let left = (0..index).rev().find(|&i| !ignored(input[i]));
    let Some(left) = left else {
        return true;
    };
    let a = wb(input[left]);
    let b = wb(input[index]);
    let previous = (0..left)
        .rev()
        .find(|&i| !ignored(input[i]))
        .map(|i| wb(input[i]));
    let next = (index + 1..input.len())
        .find(|&i| !ignored(input[i]))
        .map(|i| wb(input[i]));
    if letter(a) && letter(b)
        || a == 6 && b == 6
        || letter(a) && b == 6
        || a == 6 && letter(b)
        || a == 3 && b == 3
    {
        return false;
    }
    if letter(a) && mid_letter(b) && next.is_some_and(letter)
        || mid_letter(a) && letter(b) && previous.is_some_and(letter)
    {
        return false;
    }
    if a == 14 && b == 15
        || a == 14 && b == 16 && next == Some(14)
        || a == 16 && b == 14 && previous == Some(14)
    {
        return false;
    }
    if a == 6 && mid_numeric(b) && next == Some(6)
        || mid_numeric(a) && b == 6 && previous == Some(6)
    {
        return false;
    }
    if matches!(a, 1 | 14 | 6 | 3 | 7) && b == 7 || a == 7 && matches!(b, 1 | 14 | 6 | 3) {
        return false;
    }
    if a == 13 && b == 13 {
        let mut count = 0;
        for c in input[..index].iter().rev().filter(|c| !ignored(**c)) {
            if wb(*c) != 13 {
                break;
            }
            count += 1;
        }
        if count % 2 == 1 {
            return false;
        }
    }
    true
}
fn casing(input: &[char], operation: usize) -> Result<Vec<char>> {
    let mut out = Vec::new();
    let mut titled = false;
    for (index, &c) in input.iter().enumerate() {
        if operation == 2 && word_boundary(input, index) {
            titled = false;
        }
        let op = if operation == 2 {
            if !titled && properties(c) & 16 != 0 {
                titled = true;
                2
            } else if titled {
                1
            } else {
                out.push(c);
                continue;
            }
        } else {
            operation
        };
        if op == 1 && c == '\u{03a3}' && final_sigma(input, index) {
            out.push('\u{03c2}');
        } else {
            full(c, op, &mut out);
        }
        if out.len() > SCALAR_LIMIT {
            return Err(Error::new(
                ErrorKind::Resource,
                "Unicode result size limit exceeded",
            ));
        }
    }
    Ok(out)
}
fn combining(c: char) -> u32 {
    properties(c) >> 16 & 255
}
fn compose(a: char, b: char) -> Option<char> {
    let (base, count) = section(3);
    let key = (a as u32, b as u32);
    let mut lo = 0;
    let mut hi = count;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let at = base + mid * 12;
        match (word(at), word(at + 4)).cmp(&key) {
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
            Ordering::Equal => return char::from_u32(word(at + 8)),
        }
    }
    None
}
fn normalize(
    input: &[char],
    compatibility: bool,
    composition: bool,
    mut fuel: usize,
) -> Result<Vec<char>> {
    let mut decomposed = Vec::new();
    for &c in input {
        let old = decomposed.len();
        full(c, if compatibility { 5 } else { 4 }, &mut decomposed);
        if decomposed.len() > SCALAR_LIMIT {
            return Err(Error::new(
                ErrorKind::Resource,
                "Unicode result size limit exceeded",
            ));
        }
        for i in old..decomposed.len() {
            let ccc = combining(decomposed[i]);
            let mut index = i;
            if ccc == 0 {
                continue;
            }
            while index > 0 && combining(decomposed[index - 1]) > ccc {
                if fuel == 0 {
                    return Err(Error::new(
                        ErrorKind::Resource,
                        "Unicode normalization work limit exceeded",
                    ));
                }
                fuel -= 1;
                decomposed.swap(index, index - 1);
                index -= 1;
            }
        }
    }
    if !composition {
        return Ok(decomposed);
    }
    let mut out = Vec::new();
    let mut starter = None;
    let mut previous = 0;
    for c in decomposed {
        let ccc = combining(c);
        if let Some(index) = starter {
            if previous == 0 || previous < ccc {
                if let Some(composite) = compose(out[index], c) {
                    out[index] = composite;
                    continue;
                }
            }
        }
        if ccc == 0 {
            starter = Some(out.len());
        }
        previous = ccc;
        out.push(c);
    }
    Ok(out)
}
pub(crate) fn call(vm: &mut Vm, name: &str, args: Vec<Value>) -> Result<Value> {
    let comparison = name.starts_with("char-ci") || name.starts_with("string-ci");
    if args.len() < if comparison { 2 } else { 1 } || !comparison && args.len() != 1 {
        return Err(Error::new(
            ErrorKind::Arity,
            "Unicode argument count mismatch",
        ));
    }
    if comparison {
        let values = args
            .iter()
            .map(|v| {
                if name.starts_with("char") {
                    Ok(alloc::vec![simple(character(v)?, 3)])
                } else {
                    Ok(fold(&string(vm, v)?))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let op = if name.starts_with("char") {
            &name[7..]
        } else {
            &name[9..]
        };
        return Ok(Value::Boolean(values.windows(2).all(|w| {
            let order = w[0].cmp(&w[1]);
            match op {
                "=?" => order == Ordering::Equal,
                "<?" => order == Ordering::Less,
                ">?" => order == Ordering::Greater,
                "<=?" => order != Ordering::Greater,
                _ => order != Ordering::Less,
            }
        })));
    }
    if name.starts_with("char") {
        let c = character(&args[0])?;
        let props = properties(c);
        return Ok(match name {
            "char-upcase" => Value::Character(simple(c, 0)),
            "char-downcase" => Value::Character(simple(c, 1)),
            "char-titlecase" => Value::Character(simple(c, 2)),
            "char-foldcase" => Value::Character(simple(c, 3)),
            "char-general-category" => Value::Symbol(
                [
                    "Cn", "Lu", "Ll", "Lt", "Lm", "Lo", "Mn", "Me", "Mc", "Nd", "Nl", "No", "Zs",
                    "Zl", "Zp", "Cc", "Cf", "Co", "Cs", "Pd", "Ps", "Pe", "Pc", "Po", "Sm", "Sc",
                    "Sk", "So", "Pi", "Pf",
                ][(props >> 8 & 255) as usize]
                    .into(),
            ),
            _ => Value::Boolean(match name {
                "char-alphabetic?" => props & 1 != 0,
                "char-numeric?" => props & 128 != 0,
                "char-whitespace?" => props & 2 != 0,
                "char-upper-case?" => props & 4 != 0,
                "char-lower-case?" => props & 8 != 0,
                _ => props >> 8 & 255 == 3,
            }),
        });
    }
    let input = string(vm, &args[0])?;
    let result = match name {
        "string-upcase" => casing(&input, 0)?,
        "string-downcase" => casing(&input, 1)?,
        "string-titlecase" => casing(&input, 2)?,
        "string-foldcase" => fold(&input),
        _ => normalize(
            &input,
            name.ends_with("nfkc") || name.ends_with("nfkd"),
            name.ends_with('c'),
            vm.limits.stack_values,
        )?,
    };
    if result.len() > SCALAR_LIMIT {
        return Err(Error::new(
            ErrorKind::Resource,
            "Unicode result size limit exceeded",
        ));
    }
    vm.heap.alloc(Object::String(result, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_tables_are_sorted_and_complete() {
        assert_eq!(word(0), 0x50535531);
        for (section_index, width) in [12, 20, 28].into_iter().enumerate() {
            let (base, count) = section(section_index);
            for row in 1..count {
                assert!(word(base + (row - 1) * width) < word(base + row * width));
            }
        }
        assert_eq!(properties('\u{10ffff}') >> 8 & 255, 0);
        assert_eq!(properties('a') >> 8 & 255, 2);
    }
}
