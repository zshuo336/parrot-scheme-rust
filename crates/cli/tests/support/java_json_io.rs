use parrot_scheme_rust_cli::json_io::{self, FrameError};
use std::io::Cursor;

#[test]
fn frame_length_counts_utf8_and_writes_only_protocol() {
    let value = json_io::parse("{\"x\":\"中\"}").unwrap();
    let mut out = Vec::new();
    json_io::write(&mut out, &value).unwrap();
    assert_eq!(
        String::from_utf8(out.clone()).unwrap(),
        "Content-Length: 11\r\n\r\n{\"x\":\"中\"}"
    );
    assert_eq!(
        json_io::read(&mut Cursor::new(out)).unwrap().unwrap()["x"],
        "中"
    );
}
#[test]
fn rejects_missing_duplicate_negative_oversized_and_truncated_lengths() {
    for text in [
        "X: 2\r\n\r\n{}",
        "Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
        "Content-Length: -1\r\n\r\n",
        "Content-Length: 4194305\r\n\r\n",
        "Content-Length: 2\r\n\r\n{",
        "Content-Length: 2\r",
    ] {
        assert!(
            matches!(
                json_io::read(&mut Cursor::new(text)),
                Err(FrameError::Io(_))
            ),
            "{text}"
        );
    }
    assert!(matches!(
        json_io::read(&mut Cursor::new("a".repeat(8193))),
        Err(FrameError::Io(_))
    ));
}
#[test]
fn rejects_comments_duplicates_trailing_input_and_excessive_nesting() {
    for text in [
        "{/*x*/\"a\":1}".into(),
        "{\"a\":1,\"a\":2}".into(),
        "{}{}".into(),
        "[1,]".into(),
        format!("{}0{}", "[".repeat(130), "]".repeat(130)),
    ] {
        assert!(json_io::parse(&text).is_err(), "{text}");
    }
    assert!(json_io::parse("{\"a\":{\"x\":0,\"x\":1}}").is_err());
    assert!(json_io::parse(&format!("{}0{}", "[".repeat(128), "]".repeat(128))).is_ok());
    assert_eq!(
        json_io::parse("123456789012345678901234567890")
            .unwrap()
            .to_string(),
        "123456789012345678901234567890"
    );
}
#[test]
fn invalid_utf8_is_a_recoverable_parse_error() {
    let mut bytes = b"Content-Length: 1\r\n\r\n".to_vec();
    bytes.push(255);
    assert!(matches!(
        json_io::read(&mut Cursor::new(bytes)),
        Err(FrameError::Parse(_))
    ));
}
#[test]
fn null_results_and_request_ids_remain_in_envelope() {
    let value = json_io::parse("{\"id\":null,\"result\":null}").unwrap();
    let mut out = Vec::new();
    json_io::write(&mut out, &value).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Content-Length: 25\r\n\r\n{\"id\":null,\"result\":null}"
    );
}

#[test]
fn content_length_trims_all_java_ascii_control_boundaries() {
    for prefix in 0u8..=32 {
        for suffix in 0u8..=32 {
            let frame = format!(
                "Content-Length:{}2{} \r\n\r\n{{}}",
                char::from(prefix),
                char::from(suffix)
            );
            assert_eq!(
                json_io::read(&mut Cursor::new(frame)).unwrap(),
                Some(serde_json::json!({})),
                "prefix={prefix}, suffix={suffix}"
            );
        }
    }
    for boundary in [33u8, 127] {
        let frame = format!("Content-Length:{}2\r\n\r\n{{}}", char::from(boundary));
        assert!(matches!(
            json_io::read(&mut Cursor::new(frame)),
            Err(FrameError::Io(_))
        ));
    }
    assert!(matches!(
        json_io::read(&mut Cursor::new("Content-Length:2\r\r\n\r\n{}")),
        Err(FrameError::Io(_))
    ));
}
