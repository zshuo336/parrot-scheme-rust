// 在 Reader 的独立测试副本中，以 Unicode 15.1 官方分类检查 R6RS 词法规则。
use super::{delimiter, intraline, line_ending};
use crate::{Datum, ErrorKind, Limits, Number, read};
use std::{env, fs, path::PathBuf};

fn check_spelling(source: &str, matches: impl FnOnce(&[Datum]) -> bool) -> bool {
    match read(source, &Limits::default()) {
        Ok(forms) => matches(&forms),
        Err(error) if error.kind == ErrorKind::Reader => false,
        Err(error) => panic!("读取 {source:?} 时出现意外错误 {error:?}"),
    }
}

fn check_boundary(c: char, flags: u16, whitespace: bool) {
    let code = c as u32;
    for (source, mask) in [(format!("{c}qz"), 1), (format!("q{c}z"), 2)] {
        let symbol = check_spelling(
            &source,
            |forms| matches!(forms, [Datum::Symbol(name)] if name == &source),
        );
        assert_eq!(symbol, flags & mask != 0, "U+{code:04X} {source:?}");
    }
    let source = format!("(7{c}9)");
    let separated = check_spelling(&source, |forms| {
        matches!(forms, [Datum::List(values, None)]
            if values.as_slice() == [Datum::Number(Number::integer(7)), Datum::Number(Number::integer(9))])
    });
    assert_eq!(separated, whitespace, "U+{code:04X} 相邻整数");
}

#[test]
fn unicode_reader_rules_and_source_boundaries() {
    const SCALARS: usize = 0x110000 - 0x800;
    let directory = PathBuf::from(env::var_os("SCHEME_UCD_INPUTS").unwrap());
    let data = fs::read(directory.join("scalars.bin")).unwrap();
    assert_eq!(&data[..4], b"PSU1");
    assert_eq!(
        u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize,
        SCALARS
    );
    assert_eq!(data.len(), 8 + SCALARS * 19);
    let mut previous = None;
    let mut last_checked = None;
    let mut boundaries = 0usize;
    let mut scalars = 0usize;
    for (c, record) in (0..=0x10ffff)
        .filter_map(char::from_u32)
        .zip(data[8..].chunks_exact(19))
    {
        let category = record[0];
        let flags = u16::from_be_bytes([record[1], record[2]]);
        assert!(category < 30 && flags < 512);
        // scalars.bin 的类别顺序由上游 UCD 生成器固定，23..=25 对应 Zs、Zl、Zp。
        let whitespace = matches!(c, '\t'..='\r' | '\u{85}') || (23..=25).contains(&category);
        let code = c as u32;
        assert_eq!(
            crate::unicode::whitespace(c),
            whitespace,
            "U+{code:04X} 空白"
        );
        assert_eq!(
            delimiter(c),
            whitespace || "()[]\";#".contains(c),
            "U+{code:04X} 分隔符"
        );
        assert_eq!(
            intraline(c),
            c == '\t' || category == 23,
            "U+{code:04X} 续行空白"
        );
        assert_eq!(
            line_ending(c),
            matches!(code, 10 | 13 | 0x85 | 0x2028),
            "U+{code:04X} 行尾"
        );
        if c.is_ascii()
            || previous
                .is_none_or(|(p, cat, f, _)| p as u32 + 1 != code || (cat, f) != (category, flags))
        {
            if let Some((p, _, f, ws)) = previous.filter(|v| Some(v.0) != last_checked) {
                check_boundary(p, f, ws);
                boundaries += 1;
            }
            check_boundary(c, flags, whitespace);
            boundaries += 1;
            last_checked = Some(c);
        }
        previous = Some((c, category, flags, whitespace));
        scalars += 1;
    }
    if let Some((c, _, flags, ws)) = previous.filter(|v| Some(v.0) != last_checked) {
        check_boundary(c, flags, ws);
        boundaries += 1;
    }
    assert_eq!(scalars, SCALARS);
    println!(
        "\nreader-scalars={scalars} class-checks={} source-scalars={boundaries} source-checks={}",
        scalars * 4,
        boundaries * 3
    );
}
