/// 宿主回调流及字节向量转换按冻结JDK替换非法UTF8；R6RS转码器另有消费规则。
pub(crate) fn next(bytes: &[u8], finish: bool) -> Option<(char, usize)> {
    let first = *bytes.first()?;
    let width = match first {
        0..=0x7f => return Some((char::from(first), 1)),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Some(('\u{fffd}', 1)),
    };
    let mut scalar = u32::from(first & (0x7f >> width));
    for index in 1..width {
        let Some(&byte) = bytes.get(index) else {
            return finish.then_some(('\u{fffd}', index));
        };
        if !(0x80..=0xbf).contains(&byte)
            || index == 1
                && ((first == 0xe0 && byte < 0xa0)
                    || (first == 0xf0 && byte < 0x90)
                    || (first == 0xf4 && byte > 0x8f))
        {
            return Some(('\u{fffd}', index));
        }
        scalar = (scalar << 6) | u32::from(byte & 0x3f);
    }
    // JDK将完整surrogate编码作为一个错误消费，不能用Rust from_utf8的逐字节错误替代。
    Some((char::from_u32(scalar).unwrap_or('\u{fffd}'), width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
    use sha2::{Digest, Sha256};

    fn record(digest: &mut Sha256, output: &str) {
        digest.update((output.len() as u32).to_be_bytes());
        digest.update(output.as_bytes());
    }
    fn sample(digest: &mut Sha256, bytes: &[u8]) {
        let mut pending = Vec::new();
        let mut output = String::new();
        for byte in bytes {
            pending.push(*byte);
            while let Some((scalar, count)) = next(&pending, false) {
                output.push(scalar);
                pending.drain(..count);
            }
            assert!(pending.len() <= 3);
            record(digest, &output);
        }
        while let Some((scalar, count)) = next(&pending, true) {
            output.push(scalar);
            pending.drain(..count);
        }
        assert!(pending.is_empty());
        record(digest, &output);
    }
    #[test]
    fn all_frozen_jdk_incremental_utf8_buckets_match() {
        let expected: BTreeMap<_, _> = include_str!("../tests/fixtures/host-utf8.tsv")
            .lines()
            .map(|line| line.split_once('\t').unwrap())
            .collect();
        assert_eq!(expected.len(), 262);
        let check = |name: &str, digest: Sha256| {
            assert_eq!(format!("{:x}", digest.finalize()), expected[name], "{name}");
        };
        let mut single = Sha256::new();
        for a in 0..=255 {
            sample(&mut single, &[a]);
        }
        check("one", single);
        for a in 0..=255 {
            let mut pairs = Sha256::new();
            for b in 0..=255 {
                sample(&mut pairs, &[a, b]);
            }
            check(&format!("two-{a}"), pairs);
        }
        for a in [0xe0, 0xed, 0xef] {
            let mut triples = Sha256::new();
            for b in 0..=255 {
                for c in 0..=255 {
                    sample(&mut triples, &[a, b, c]);
                }
            }
            check(&format!("three-{a}"), triples);
        }
        let edges = [0, 0x41, 0x7f, 0x80, 0x9f, 0xa0, 0xbf, 0xc0, 0xff];
        for a in [0xf0, 0xf4] {
            let mut quads = Sha256::new();
            for b in 0..=255 {
                for c in edges {
                    for d in edges {
                        sample(&mut quads, &[a, b, c, d]);
                    }
                }
            }
            check(&format!("four-{a}"), quads);
        }
    }
}
