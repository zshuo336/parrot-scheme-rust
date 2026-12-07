use parrot_scheme_rust::{Datum, Vm};

fn eval(vm: &mut Vm, body: &str) -> Vec<String> {
    vm.eval_named(
        "transcoder-contract.ss",
        &format!("(import (rnrs) (rnrs eval)) {body}"),
    )
    .unwrap()
    .values
}
fn malformed(vm: &mut Vm, bytes: &str, codec: &str, expected: &[i32], callback: bool) {
    for mode in ["replace", "ignore", "raise"] {
        let tx =
            format!("(make-transcoder ({codec}) (eol-style none) (error-handling-mode {mode}))");
        let port = if callback {
            format!(
                "(let ((raw (open-bytevector-input-port {bytes}))) (transcoded-port (make-custom-binary-input-port \"octets\" (lambda (buffer start count) (let ((n (get-bytevector-n! raw buffer start (min count 1)))) (if (eof-object? n) 0 n))) #f #f #f) {tx}))"
            )
        } else {
            format!("(open-bytevector-input-port {bytes} {tx})")
        };
        let body = format!(
            "(let ((p {port})) (let loop ((result '()) (remaining 64)) (if (= remaining 0) 'stuck (let ((c (guard (error ((i/o-decoding-error? error) -1)) (get-char p)))) (if (eof-object? c) (reverse result) (loop (cons (if (char? c) (char->integer c) c) result) (- remaining 1)))))))"
        );
        let values = expected
            .iter()
            .filter_map(|n| match (mode, *n) {
                ("ignore", 65533) => None,
                ("raise", 65533) => Some("-1".into()),
                _ => Some(n.to_string()),
            })
            .collect::<Vec<String>>();
        assert_eq!(
            eval(vm, &body),
            [format!("({})", values.join(" "))],
            "{codec} {mode} {bytes} callback={callback}"
        );
    }
}

#[test]
fn malformed_utf8_and_utf16_preserve_maximal_subparts_and_suffixes() {
    let mut vm = Vm::default();
    for (bytes, expected) in [
        ("#vu8(255 65)", vec![65533, 65]),
        ("#vu8(194 65)", vec![65533, 65]),
        ("#vu8(224 128 128 65)", vec![65533, 65533, 65533, 65]),
        ("#vu8(237 160 128 65)", vec![65533, 65533, 65533, 65]),
        (
            "#vu8(244 144 128 128 65)",
            vec![65533, 65533, 65533, 65533, 65],
        ),
        ("#vu8(192 175 65)", vec![65533, 65533, 65]),
        ("#vu8(240 159 152 65)", vec![65533, 65]),
        ("#vu8(240 159)", vec![65533]),
        ("#vu8(226 130)", vec![65533]),
        ("#vu8(194)", vec![65533]),
    ] {
        malformed(&mut vm, bytes, "utf-8-codec", &expected, false);
    }
    for (bytes, expected) in [
        ("#vu8(254 255 216 0 0 65)", vec![65533, 65]),
        ("#vu8(255 254 0 216 65 0)", vec![65533, 65]),
        ("#vu8(254 255 220 0 0 65)", vec![65533, 65]),
        ("#vu8(255 254 0 220 65 0)", vec![65533, 65]),
        ("#vu8(254 255 216 0 65)", vec![65533, 65533]),
        ("#vu8(255 254 0 216 65)", vec![65533, 65533]),
        ("#vu8(254)", vec![65533]),
        ("#vu8(255)", vec![65533]),
    ] {
        malformed(&mut vm, bytes, "utf-16-codec", &expected, false);
    }
}

#[test]
fn one_byte_callbacks_and_ignored_prefixes_preserve_bom_and_codec_state() {
    let mut vm = Vm::default();
    malformed(
        &mut vm,
        "#vu8(65 240 159 152 128 255 66 240 159)",
        "utf-8-codec",
        &[65, 128512, 65533, 66, 65533],
        true,
    );
    malformed(
        &mut vm,
        "#vu8(254 255 254 255 216 61 222 0 216 0 0 65 216)",
        "utf-16-codec",
        &[65279, 128512, 65533, 65, 65533],
        true,
    );
    malformed(
        &mut vm,
        "#vu8(255 254 255 254 61 216 0 222 0 216 65 0 216)",
        "utf-16-codec",
        &[65279, 128512, 65533, 65, 65533],
        true,
    );
    for callback in [false, true] {
        malformed(
            &mut vm,
            "#vu8(255 239 187 191 65)",
            "utf-8-codec",
            &[65533, 65279, 65],
            callback,
        );
    }
}

#[test]
fn seeded_unicode_matches_independent_utf8_and_both_utf16_encodings() {
    let mut text = String::from(
        "\u{feff}\0\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
    );
    let mut seed = (624178u64 ^ 0x5deece66d) & ((1 << 48) - 1);
    for _ in 0..2048 {
        loop {
            let cp = loop {
                seed = seed.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
                let bits = (seed >> 17) as u32;
                let value = bits % 0x110000;
                if bits.wrapping_sub(value).wrapping_add(0x10ffff) <= i32::MAX as u32 {
                    break value;
                }
            };
            if let Some(c) = char::from_u32(cp) {
                text.push(c);
                break;
            }
        }
    }
    let mut vm = Vm::default();
    for order in 0..3 {
        let bytes = if order == 0 {
            text.as_bytes().to_vec()
        } else {
            format!("\u{feff}{text}")
                .encode_utf16()
                .flat_map(|u| {
                    if order == 1 {
                        u.to_be_bytes()
                    } else {
                        u.to_le_bytes()
                    }
                })
                .collect()
        };
        let expected = Datum::String(if order == 0 {
            text.chars().skip(1).collect()
        } else {
            text.clone()
        })
        .write();
        let bytes = Datum::Bytevector(bytes).write();
        let codec = if order == 0 {
            "utf-8-codec"
        } else {
            "utf-16-codec"
        };
        assert_eq!(
            eval(
                &mut vm,
                &format!(
                    "(string=? {expected} (bytevector->string {bytes} (make-transcoder ({codec}) (eol-style none))))"
                )
            ),
            ["#t"]
        );
    }
}

#[cfg(feature = "std")]
#[test]
fn utf16_os_file_keeps_both_encoding_bom_and_leading_data_bom() {
    let path = std::env::temp_dir().join(format!("scheme-utf16-{}.txt", std::process::id()));
    let filename = Datum::String(path.to_str().unwrap().into()).write();
    let mut vm = Vm::default();
    vm.set_filesystem(Some(std::sync::Arc::new(parrot_scheme_rust::OsFileSystem)))
        .unwrap();
    let tx = "(make-transcoder (utf-16-codec) (eol-style none))";
    let result = eval(
        &mut vm,
        &format!(
            "(let ((p (open-file-output-port {filename} (file-options) (buffer-mode none) {tx}))) (put-string p \"\\xFEFF;A\") (close-port p)) (let ((p (open-file-input-port {filename} (file-options) (buffer-mode none) {tx}))) (map char->integer (string->list (get-string-all p))))"
        ),
    );
    assert_eq!(result, ["(65279 65)"]);
    assert_eq!(std::fs::read(&path).unwrap(), [254, 255, 254, 255, 0, 65]);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn every_codec_call_shape_and_argument_domain_raises_assertion() {
    let mut forms = [
        "(make-transcoder #f)",
        "(make-transcoder (utf-8-codec) #f)",
        "(make-transcoder (utf-8-codec) 'wrong)",
        "(make-transcoder (utf-8-codec) 'none #f)",
        "(make-transcoder (utf-8-codec) 'none 'wrong)",
        "(bytevector->string #f (native-transcoder))",
        "(bytevector->string #vu8() #f)",
        "(string->bytevector #f (native-transcoder))",
        "(string->bytevector \"\" #f)",
        "(make-transcoder)",
        "(make-transcoder (utf-8-codec) 'none 'replace #f)",
        "(bytevector->string #vu8())",
        "(bytevector->string #vu8() (native-transcoder) #f)",
        "(string->bytevector \"\")",
        "(string->bytevector \"\" (native-transcoder) #f)",
    ]
    .map(String::from)
    .to_vec();
    for name in [
        "latin-1-codec",
        "utf-8-codec",
        "utf-16-codec",
        "native-eol-style",
        "native-transcoder",
    ] {
        forms.push(format!("({name} #f)"));
    }
    for name in [
        "transcoder-codec",
        "transcoder-eol-style",
        "transcoder-error-handling-mode",
    ] {
        for args in ["", "#f", "(native-transcoder) #f"] {
            forms.push(format!("({name} {args})"));
        }
    }
    let mut vm = Vm::default();
    for form in forms {
        assert_eq!(
            eval(
                &mut vm,
                &format!("(guard (c ((assertion-violation? c) #t)) {form} #f)")
            ),
            ["#t"],
            "{form}"
        );
    }
}
