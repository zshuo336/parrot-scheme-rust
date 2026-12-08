use parrot_scheme_rust::{HostIo, HostIoResult, HostStream};
use parrot_scheme_rust_cli::run;
use std::{
    fs,
    io::{Cursor, Read},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
static SERIAL: AtomicUsize = AtomicUsize::new(0);
#[path = "support/java_formatter.rs"]
mod formatter;
#[path = "support/java_json_io.rs"]
mod json_io;
#[path = "support/java_language_document.rs"]
mod language_document;
#[path = "support/java_language_server.rs"]
mod language_server;
#[path = "support/java_language_tools.rs"]
mod language_tools;
#[path = "support/java_packaged.rs"]
mod packaged;
#[path = "support/r6rs_procedure_calls.rs"]
mod r6rs_procedure_calls;
#[path = "support/java_repl.rs"]
mod repl;
#[path = "support/java_source_diagnostics.rs"]
mod source_diagnostics;
struct Packaged(Directory);
#[test]
fn default_transcoder_uses_the_host_line_separator() {
    let fixture = Packaged::new();
    fixture.source(
        "host-eol.ss",
        r#"(import (rnrs))
        (define (encode tx) (bytevector->u8-list (string->bytevector "\n" tx)))
        (write (list (native-eol-style) (encode (native-transcoder))
                     (encode (make-transcoder (utf-8-codec)))
                     (encode (make-transcoder (utf-8-codec) (eol-style lf)))))
        (newline)"#,
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_parrot-scheme-rust"))
        .current_dir(&fixture.0.0)
        .env("PARROT_SCHEME_LINE_SEPARATOR", "\r\n")
        .arg("host-eol.ss")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stderr, b"");
    assert_eq!(output.stdout, b"(crlf (13 10) (13 10) (10))\r\n");
}
#[test]
fn packaged_work_budget_cannot_be_caught_by_scheme_guard() {
    let fixture = Packaged::new();
    fixture.source(
        "work.ss",
        "(import (rnrs)) (guard (c (else 'caught)) (let loop () (loop)))",
    );
    fixture.execute(
        1,
        "",
        "",
        "",
        &["--work-budget", "20000", "$file:work.ss"],
        &["Work budget exhausted"],
        &[],
    );
}
impl Packaged {
    fn new() -> Self {
        Self(Directory::new())
    }
    fn source(&self, name: &str, text: &str) {
        self.0.file(name, text);
    }
    #[allow(clippy::too_many_arguments)]
    fn execute(
        &self,
        status: i32,
        input: &str,
        expected_errors: &str,
        expected_output: &str,
        args: &[&str],
        diagnostics: &[&str],
        absent: &[&str],
    ) {
        use std::{
            io::Write,
            process::{Command, Stdio},
            time::{Duration, Instant},
        };
        let output_path = self.0.0.join("stdout.txt");
        let error_path = self.0.0.join("stderr.txt");
        let arguments = args
            .iter()
            .map(|s| {
                s.strip_prefix("$file:").map_or_else(
                    || (*s).to_string(),
                    |name| self.0.0.join(name).to_str().unwrap().into(),
                )
            })
            .collect::<Vec<_>>();
        let mut child = Command::new(env!("CARGO_BIN_EXE_parrot-scheme-rust"))
            .args(arguments)
            .current_dir(&self.0.0)
            .stdin(Stdio::piped())
            .stdout(fs::File::create(&output_path).unwrap())
            .stderr(fs::File::create(&error_path).unwrap())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let started = Instant::now();
        let exit = loop {
            if let Some(exit) = child.try_wait().unwrap() {
                break exit;
            }
            if started.elapsed() > Duration::from_secs(20) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("CLI exceeded the original Java integration budget");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let errors = fs::read_to_string(error_path).unwrap();
        assert_eq!(exit.code(), Some(status), "{errors}");
        if status == 0 {
            assert_eq!(errors, expected_errors);
        } else {
            assert!(!errors.is_empty());
        }
        assert_eq!(fs::read_to_string(output_path).unwrap(), expected_output);
        for diagnostic in diagnostics {
            assert!(
                errors.contains(diagnostic),
                "{errors} does not contain {diagnostic}"
            );
        }
        for path in absent {
            assert!(!self.0.0.join(path).exists());
        }
    }
}
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "parrot-rust-cli-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, source: impl AsRef<[u8]>) -> String {
        let path = self.0.join(name);
        fs::write(&path, source).unwrap();
        path.to_str().unwrap().into()
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
#[derive(Default)]
struct Streams {
    input: Mutex<Cursor<Vec<u8>>>,
    output: Mutex<Vec<u8>>,
    errors: Mutex<Vec<u8>>,
    broken: bool,
}
impl Streams {
    fn output(&self) -> String {
        String::from_utf8(self.output.lock().unwrap().clone()).unwrap()
    }
    fn errors(&self) -> String {
        String::from_utf8(self.errors.lock().unwrap().clone()).unwrap()
    }
    fn run(self: &Arc<Self>, args: &[&str]) -> i32 {
        run(
            &args.iter().map(|s| (*s).into()).collect::<Vec<_>>(),
            self.clone(),
        )
    }
}
impl HostIo for Streams {
    fn read(&self, buffer: &mut [u8]) -> HostIoResult<usize> {
        Ok(self.input.lock().unwrap().read(buffer)?)
    }
    fn write(&self, stream: HostStream, bytes: &[u8]) -> HostIoResult<()> {
        if stream == HostStream::Output && self.broken {
            return Err(Box::new(std::io::Error::other("pipe closed")));
        }
        match stream {
            HostStream::Output => self.output.lock().unwrap().extend_from_slice(bytes),
            HostStream::Error => self.errors.lock().unwrap().extend_from_slice(bytes),
        }
        Ok(())
    }
    fn flush(&self, _: HostStream) -> HostIoResult<()> {
        Ok(())
    }
}
#[test]
fn loads_libraries_and_prints_every_value() {
    let d = Directory::new();
    let streams = Arc::<Streams>::default();
    let library = d.file(
        "number.sls",
        "(library (number) (export n) (import (rnrs base)) (define n 7))",
    );
    let source = d.file(
        "program.ss",
        "(import (rnrs base) (number)) (values n (+ n 1))",
    );
    assert_eq!(streams.run(&["--library", &library, &source]), 0);
    assert_eq!(streams.output(), "7\n8\n");
    assert_eq!(streams.errors(), "");
}
#[test]
fn usage_missing_sources_and_strict_utf8() {
    let d = Directory::new();
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&[]), 0);
    assert_eq!(streams.run(&["--library"]), 2);
    assert_eq!(streams.run(&["--unknown"]), 2);
    assert_eq!(streams.run(&[d.0.join("missing.ss").to_str().unwrap()]), 1);
    let invalid = d.file("invalid.ss", [0xc0, 0x80]);
    assert_eq!(streams.run(&[&invalid]), 1);
    assert_eq!(streams.run(&[d.0.to_str().unwrap()]), 1);
}
#[test]
fn source_bounds_and_duplicate_library_files() {
    let d = Directory::new();
    let streams = Arc::<Streams>::default();
    let large = d.file("large.ss", vec![0; 1_048_577]);
    assert_eq!(streams.run(&[&large]), 1);
    let library = d.file("library.sls", "(library (empty) (export) (import))");
    let source = d.file("program.ss", "(import (empty))");
    assert_eq!(
        streams.run(&["--library", &library, "--library", &library, &source]),
        1
    );
    let alias = d.0.join(".").join("library.sls");
    assert_eq!(
        streams.run(&[
            "--library",
            &library,
            "--library",
            alias.to_str().unwrap(),
            &source
        ]),
        1
    );
}
#[test]
fn exit_status_and_missing_library() {
    let d = Directory::new();
    let streams = Arc::<Streams>::default();
    let source = d.file("exit.ss", "(exit 7) unbound");
    assert_eq!(streams.run(&[&source]), 7);
    assert_eq!(streams.output(), "");
    let bad = d.file("bad.ss", "(import (missing))");
    assert_eq!(streams.run(&["--", &bad]), 1);
    assert!(streams.errors().contains("missing"));
}
#[test]
fn arguments_after_program_are_literal() {
    let d = Directory::new();
    let streams = Arc::<Streams>::default();
    let source = d.file("args.ss", "(import (rnrs)) (cdr (command-line))");
    assert_eq!(streams.run(&[&source, "", "--library", "中文", "--"]), 0);
    assert_eq!(streams.output(), "(\"\" \"--library\" \"中文\" \"--\")\n");
    assert_eq!(streams.errors(), "");
}
#[test]
fn stdin_stdout_stderr_are_independent() {
    let d = Directory::new();
    let streams = Arc::new(Streams {
        input: Mutex::new(Cursor::new(b"42".to_vec())),
        ..Default::default()
    });
    let source = d.file(
        "stdin.ss",
        "(import (rnrs)) (display \"warn\" (current-error-port)) (read)",
    );
    assert_eq!(streams.run(&[&source]), 0);
    assert_eq!(streams.output(), "42\n");
    assert_eq!(streams.errors(), "warn");
}
#[test]
fn broken_output_never_reports_success() {
    let d = Directory::new();
    for source in ["42", "(display \"x\")"] {
        let streams = Arc::new(Streams {
            broken: true,
            ..Default::default()
        });
        let path = d.file("broken.ss", source);
        assert_eq!(streams.run(&[&path]), 1);
    }
}
#[path = "support/java_cli_boundary.rs"]
mod cli_boundary;
#[path = "support/java_main_diagnostics.rs"]
mod main_diagnostics;

#[test]
fn numerical_tower_programs_match_the_upstream_outputs() {
    check_report_programs(include_str!("support/numerical-tower.json"), 7);
}

#[test]
fn base_expression_programs_match_the_upstream_outputs() {
    check_report_programs(include_str!("support/base-expression-forms.json"), 5);
}

#[test]
fn arithmetic_report_programs_match_the_upstream_outputs() {
    check_report_programs(include_str!("support/arithmetic-report.json"), 3);
}

fn check_report_programs(fixture: &str, expected: usize) {
    let corpus: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let directory = Directory::new();
    let cases = corpus["cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected);
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let path = directory.file(&format!("{id}.sps"), case["program"].as_str().unwrap());
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_parrot-scheme-rust"))
            .arg(path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{id}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty(), "{id}");
        assert_eq!(
            output.stdout,
            case["stdout"].as_str().unwrap().as_bytes(),
            "{id}"
        );
    }
}
