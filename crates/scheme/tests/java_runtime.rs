use parrot_scheme_rust::{Limits, Vm};
#[cfg(feature = "std")]
#[path = "support/java_cancellation.rs"]
mod java_cancellation;
#[cfg(feature = "std")]
#[path = "support/java_control.rs"]
mod java_control;
#[cfg(feature = "std")]
#[path = "support/java_executor.rs"]
mod java_executor;
#[cfg(feature = "std")]
#[path = "support/java_fiber.rs"]
mod java_fiber;
#[path = "support/java_files.rs"]
mod java_files;
#[path = "support/java_host_io.rs"]
mod java_host_io;
#[cfg(feature = "std")]
#[path = "support/java_interaction.rs"]
mod java_interaction;
#[path = "support/java_native.rs"]
mod java_native;
#[path = "support/java_numeric.rs"]
mod java_numeric;
#[path = "support/java_references.rs"]
mod java_references;
#[path = "support/java_source.rs"]
mod java_source;
#[path = "support/java_values.rs"]
mod java_values;

#[test]
fn java_program_context_arguments() {
    let mut vm = Vm::default();
    vm.set_command_line(
        ["main.ss", "", "中文", "--library"]
            .map(String::from)
            .to_vec(),
    )
    .unwrap();
    assert_eq!(
        vm.eval("(import (rnrs programs)) (command-line)")
            .unwrap()
            .values,
        ["(\"main.ss\" \"\" \"中文\" \"--library\")"]
    );
}
#[test]
fn java_program_context_snapshots() {
    let mut vm = Vm::default();
    vm.set_command_line(["a.ss", "b"].map(String::from).to_vec())
        .unwrap();
    assert_eq!(vm.eval("(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) (define first (command-line)) (string-set! (car first) 0 #\\z) (set-cdr! first '()) (command-line)").unwrap().values,
        ["(\"a.ss\" \"b\")"]);
}
#[test]
fn java_program_context_dynamic_eval() {
    let mut vm = Vm::default();
    vm.set_command_line(["main", "arg"].map(String::from).to_vec())
        .unwrap();
    assert_eq!(
        vm.eval(
            "(import (rnrs) (rnrs eval)) (eval '(command-line) (environment '(rnrs programs)))"
        )
        .unwrap()
        .values,
        ["(\"main\" \"arg\")"]
    );
}
#[test]
fn java_program_context_invalid_sizes() {
    let mut vm = Vm::default();
    for arguments in [
        Vec::new(),
        vec!["x".into(); 4097],
        vec!["x".repeat(1_048_577)],
    ] {
        assert_eq!(
            vm.set_command_line(arguments).unwrap_err().kind.code(),
            "range"
        );
    }
}

const PORT_IMPORT: &str = "(import (rnrs) (rnrs mutable-pairs) (rnrs mutable-strings)) ";

fn scheme_string(text: &str) -> String {
    let mut literal = String::from("\"");
    for c in text.chars() {
        literal.push_str(&format!("\\x{:x};", c as u32));
    }
    literal.push('"');
    literal
}

fn callback_source(text: &str) -> String {
    format!(
        "{PORT_IMPORT}(define source (open-string-input-port {})) \
        (define p (make-custom-textual-input-port \"datum\" (lambda (b s n) \
        (let ((count (get-string-n! source b s n))) (if (eof-object? count) 0 count))) #f #f #f)) ",
        scheme_string(text)
    )
}
#[test]
fn callback_reader_utf8_offsets_line_endings_and_stream_identity() {
    let text = "\n (\"😀\"\r\n .";
    let failure = Vm::default()
        .eval_named("datum.ss", &format!("{}(read p)", callback_source(text)))
        .unwrap_err();
    assert_eq!(failure.kind, parrot_scheme_rust::ErrorKind::Reader);
    let span = failure.span.unwrap();
    assert_eq!(span.name, "<input-port>");
    assert_eq!(span.end_byte, text.len());
    assert_eq!(span.line, 3);
    assert!(span.source.is_none());
}

// java.util.Random 的原始 48 位 LCG，保留 Java 测试的全部随机样本。
struct JavaRandom(u64);
impl JavaRandom {
    fn new(seed: u64) -> Self {
        Self((seed ^ 0x5deece66d) & ((1 << 48) - 1))
    }
    fn next(&mut self, bound: u32) -> u32 {
        loop {
            self.0 = (self.0.wrapping_mul(0x5deece66d).wrapping_add(11)) & ((1 << 48) - 1);
            let bits = (self.0 >> 17) as u32;
            let value = bits % bound;
            if bits - value <= i32::MAX as u32 - (bound - 1) {
                return value;
            }
        }
    }
}

#[test]
fn java_random_scalar_transcoder_roundtrip() {
    let mut random = JavaRandom::new(731);
    for run in 0..50 {
        let mut text = String::new();
        while text.chars().count() < 100 {
            if let Some(c) = char::from_u32(random.next(0x110000)) {
                text.push(c);
            }
        }
        let literal = scheme_string(&text);
        let codec = if run % 2 == 0 {
            "utf-8-codec"
        } else {
            "utf-16-codec"
        };
        let program = format!(
            "{PORT_IMPORT}(define tx (make-transcoder ({codec}) (eol-style none))) \
            (string=? {literal} (bytevector->string (string->bytevector {literal} tx) tx))"
        );
        assert_eq!(
            Vm::default().eval(&program).unwrap().values,
            ["#t"],
            "run {run}"
        );
    }
}

#[test]
fn java_standard_ports_reset_between_evaluations() {
    let mut vm = Vm::default();
    let first = vm
        .eval("(display \"a\") (close-output-port (current-output-port))")
        .unwrap();
    let second = vm.eval("(write-char #\\b) (newline)").unwrap();
    assert_eq!(first.output + &second.output, "ab\n");
}

#[test]
fn java_custom_output_budget() {
    for callback in ["(lambda args 0)", "(lambda args (let loop () (loop)))"] {
        let mut vm = Vm::new(Limits {
            instructions: 5000,
            ..Limits::default()
        })
        .unwrap();
        let failure = vm.eval(&format!("{PORT_IMPORT}(put-u8 (make-custom-binary-output-port \"blocked\" {callback} #f #f #f) 1)")).unwrap_err();
        assert_eq!(failure.kind.code(), "resource", "{callback}");
    }
}

#[test]
fn java_custom_stream_frames() {
    let result = Vm::default()
        .eval(&format!(
            "{}(string-length (get-string-all p))",
            callback_source(&"a".repeat(5000))
        ))
        .unwrap();
    assert_eq!(result.values, ["5000"]);
    assert!(
        result.statistics.max_frames < 30,
        "Callback frames accumulated: {}",
        result.statistics.max_frames
    );
}

#[test]
fn java_native_stream_budget() {
    let mut vm = Vm::new(Limits {
        instructions: 5000,
        ..Limits::default()
    })
    .unwrap();
    let failure = vm
        .eval(&format!(
            "{PORT_IMPORT}(get-string-all (open-string-input-port (make-string 100000 #\\a)))"
        ))
        .unwrap_err();
    assert_eq!(failure.kind.code(), "resource");
}

#[test]
fn java_callback_reader_scalar_rules() {
    for text in [
        "#t",
        "#F",
        "foo\\x3b;bar",
        "\\x66;oo",
        "->value",
        "...",
        "+",
        "-",
        "#e#x2a",
        "#i#b110",
        "-5/3",
        "3+4i",
        "+nan.0",
        "2.5|53",
        "#\\space",
        "#\\x1f600",
        "#\\;",
        "#\\\\",
        "#\\\"",
    ] {
        callback_matches_synchronous(text);
    }
}

fn callback_matches_synchronous(text: &str) {
    let expected = Vm::default()
        .eval(&format!(
            "{PORT_IMPORT}(get-datum (open-string-input-port {}))",
            scheme_string(text)
        ))
        .unwrap();
    let actual = Vm::default()
        .eval(&format!("{}(get-datum p)", callback_source(text)))
        .unwrap();
    assert_eq!(actual.values, expected.values, "{text:?}");
}

#[test]
fn java_callback_reader_compound_rules() {
    for text in [
        "[1 (2 . 3) #(4 #vu8(5 6))]",
        "'(a . b)",
        "`(a ,b ,@c)",
        "#'(a)",
        "#`(a #,b #,@c)",
        "#|a #|b|# c|# #;#;ignored ignored 42",
        "#!r6rs\n#;ignored #vu8(1 #xFF)",
        "; line\n  ",
        "\"A\\x1f600;\\n\\\"\\\\\"",
        "\"a\\ \t\r\n  b\"",
        "\"a\r\nb\r\u{85}c\u{2028}d\"",
    ] {
        callback_matches_synchronous(text);
    }
}

#[test]
fn java_callback_reader_growth_and_frames() {
    let body = "(string-length (symbol->string (read p)))";
    let small = Vm::default()
        .eval(&(callback_source(&"a".repeat(2000)) + body))
        .unwrap();
    let large = Vm::default()
        .eval(&(callback_source(&"a".repeat(4000)) + body))
        .unwrap();
    assert_eq!(large.values, ["4000"]);
    assert!(large.statistics.instructions < small.statistics.instructions * 3);
    let text = format!("({})", "1 ".repeat(3000));
    let list = Vm::default()
        .eval(&(callback_source(&text) + "(length (read p))"))
        .unwrap();
    assert_eq!(list.values, ["3000"]);
    assert!(
        list.statistics.max_frames < 30,
        "{}",
        list.statistics.max_frames
    );
}

#[test]
fn live_data_above_half_heap_does_not_trigger_collection_every_step() {
    let mut vm = Vm::new(Limits {
        heap_objects: 16000,
        ..Limits::default()
    })
    .unwrap();
    let result = vm.eval("(define data (let loop ((n 5000) (xs '())) (if (= n 0) xs (loop (- n 1) (cons n xs))))) \
        (let loop ((n 10000)) (unless (= n 0) (loop (- n 1)))) (list (length data) (car data))").unwrap();
    assert_eq!(result.values, ["(5000 1)"]);
    assert!(result.statistics.collections < result.statistics.instructions as usize / 100);
}

#[test]
fn java_dynamic_normal_return() {
    let result = Vm::default().eval("(dynamic-wind (lambda () (display 'in) (values)) (lambda () (values 1 2)) (lambda () (display 'out) (values 3 4)))").unwrap();
    assert_eq!(result.output, "inout");
    assert_eq!(result.values, ["1", "2"]);
}

#[test]
fn java_unhandled_object() {
    let failure = Vm::default().eval("(raise '(message 42))").unwrap_err();
    assert_eq!(failure.kind.code(), "uncaught");
    assert_eq!(failure.raised.unwrap().write(), "(message 42)");
}

#[test]
fn handler_changes_inside_same_wind_do_not_rerun_hooks() {
    let result = Vm::default().eval("(define log '()) (define saved #f) (define n 0) (define (push x) (set! log (cons x log))) (dynamic-wind (lambda () (push 'in)) (lambda () (call/cc (lambda (k) (set! saved k))) (if (= n 0) (with-exception-handler (lambda (c) 'wrong) (lambda () (set! n 1) (saved 9))) (push 'done))) (lambda () (push 'out))) (reverse log)").unwrap();
    assert_eq!(result.values, ["(in done out)"]);
}

#[test]
fn unbound_is_an_undefined_condition() {
    let result = Vm::default().eval("(guard (c (else (list (undefined-violation? c) (assertion-violation? c)))) missing-name)").unwrap();
    assert_eq!(result.values, ["(#t #f)"]);
}
