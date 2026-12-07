use super::Fixture;

const CALLBACK: &str = r#"(make-custom-binary-input/output-port "duplex"
    (lambda (b s n) (let ((k (get-bytevector-n! raw b s n))) (if (eof-object? k) 0 k)))
    (lambda (b s n) (put-bytevector raw b s n) n)
    (lambda () (port-position raw)) (lambda (i) (set-port-position! raw i))
    (lambda () (close-port raw)))"#;

fn check_file(input: &[u8], codec: &str, actions: &str, expected: &str, bytes: &[u8]) {
    for fs in Fixture::all() {
        for binary in ["raw", CALLBACK] {
            fs.put("data", input);
            let script = format!(
                r#"(define raw (open-file-input/output-port "data"
                (file-options no-create no-truncate) 'none #f))
                (define p (transcoded-port {binary} (make-transcoder ({codec}-codec) 'lf 'raise)))
                {actions}"#
            );
            assert_eq!(fs.eval(&script), expected, "{binary}");
            assert_eq!(fs.bytes("data"), bytes, "{binary}");
        }
    }
}

#[test]
fn rewriting_at_peek_overwrites_the_first_character_and_invalidates_cached_input() {
    check_file(
        b"ABC",
        "utf-8",
        r#"(lookahead-char p) (lookahead-char p)
        (put-string p "XY") (char->integer (get-char p))"#,
        "67",
        b"XYC",
    );
}

#[test]
fn lone_cr_and_combined_newline_have_different_byte_boundaries() {
    let actions = r"(get-char p) (put-char p #\X) (char->integer (get-char p))";
    check_file(b"\rAB", "utf-8", actions, "66", b"\rXB");
    check_file(b"\r\nAB", "utf-8", actions, "66", b"\r\nXB");
}

#[test]
fn multibyte_peek_and_utf16_direction_changes_preserve_byte_order() {
    check_file(
        "😀AB".as_bytes(),
        "utf-8",
        r"(lookahead-char p) (put-char p #\x1f601) (char->integer (get-char p))",
        "65",
        "😁AB".as_bytes(),
    );
    check_file(
        &[255, 254, 65, 0, 66, 0, 67, 0],
        "utf-16",
        r"(get-char p) (lookahead-char p) (put-char p #\X) (char->integer (get-char p))",
        "67",
        &[255, 254, 65, 0, 88, 0, 67, 0],
    );
}

#[test]
fn a_failed_encode_does_not_move_the_read_position() {
    check_file(
        b"AB",
        "latin-1",
        r"(lookahead-char p)
        (guard (c ((i/o-encoding-error? c) #t)) (put-char p #\x1f600))
        (char->integer (get-char p))",
        "65",
        b"AB",
    );
}

#[test]
fn eof_and_decoding_errors_commit_the_delivered_bytes() {
    check_file(
        &[255, 254],
        "utf-16",
        r"(let ((end (eof-object? (get-char p))))
        (put-char p #\X) end)",
        "#t",
        &[255, 254, 88, 0],
    );
    check_file(
        &[255, 65, 66],
        "utf-8",
        r"(guard (c ((i/o-decoding-error? c) #t))
        (lookahead-char p)) (put-char p #\X) (char->integer (get-char p))",
        "66",
        &[255, 88, 66],
    );
}

#[test]
fn a_saved_text_cookie_restores_the_position_after_an_overwrite() {
    let script = r#"(import (rnrs) (rnrs mutable-strings))
        (define data (string-copy "abc")) (define cursor 0)
        (define p (make-custom-textual-input/output-port "text"
            (lambda (b s n) (if (= cursor 3) 0 (begin (string-set! b s (string-ref data cursor))
                (set! cursor (+ cursor 1)) 1)))
            (lambda (b s n) (string-set! data cursor (string-ref b s)) (set! cursor (+ cursor 1)) 1)
            (lambda () (vector cursor)) (lambda (v) (set! cursor (vector-ref v 0))) #f))
        (lookahead-char p) (let ((mark (port-position p))) (put-string p "XY")
            (set-port-position! p mark) (list data (get-string-n p 3)))"#;
    assert_eq!(
        parrot_scheme_rust::Vm::default()
            .eval(script)
            .unwrap()
            .values,
        [r#"("XYc" "XYc")"#]
    );
}

#[test]
fn seeking_to_the_former_end_reads_the_text_appended_since_lookahead() {
    let script = r#"(import (rnrs) (rnrs mutable-strings))
        (define raw (open-file-input/output-port "growing"
          (file-options no-truncate no-create) 'none #f))
        (define p (make-custom-textual-input/output-port "ascii"
          (lambda (buf s n)
            (let ((c (get-u8 raw)))
              (if (eof-object? c) 0 (begin (string-set! buf s (integer->char c)) 1))))
          (lambda (buf s n) (put-u8 raw (char->integer (string-ref buf s))) 1)
          (lambda () (vector (port-position raw)))
          (lambda (mark) (set-port-position! raw (vector-ref mark 0)))
          (lambda () (close-port raw))))
        (let* ((empty? (port-eof? p)) (mark (port-position p)))
          (put-char p #\A) (put-string p "BC") (flush-output-port p)
          (set-port-position! p mark)
          (let* ((first (get-char p)) (tail (get-string-all p)))
            (set-port-position! p mark)
            (let ((whole (get-string-all p))) (close-port p) (list empty? first tail whole))))"#;
    for fs in Fixture::all() {
        fs.put("growing", b"");
        assert_eq!(
            fs.vm().eval(script).unwrap().values,
            [r#"(#t #\x41 "BC" "ABC")"#]
        );
        assert_eq!(fs.bytes("growing"), b"ABC");
    }
}
