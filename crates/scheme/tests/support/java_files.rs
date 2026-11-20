use parrot_scheme_rust::{
    FileError, FileErrorKind, FileHandle, FileOptions, FileResult, FileSystem, Limits, Vm,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Default)]
struct MemoryFs {
    data: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    live: Arc<AtomicUsize>,
}
struct Handle {
    fs: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    live: Arc<AtomicUsize>,
    path: String,
    position: u64,
    options: FileOptions,
}
fn failure(kind: FileErrorKind) -> FileError {
    FileError {
        kind,
        message: format!("{kind:?}"),
    }
}
impl FileSystem for MemoryFs {
    fn open(&self, path: &str, options: FileOptions) -> FileResult<Box<dyn FileHandle>> {
        let mut data = self.data.lock().unwrap();
        let exists = data.contains_key(path);
        if !exists && (!options.output || options.no_create) {
            return Err(failure(FileErrorKind::NotFound));
        }
        if exists && options.output && !options.no_create && !options.no_fail {
            return Err(failure(FileErrorKind::AlreadyExists));
        }
        let bytes = data.entry(path.into()).or_default();
        if options.output && !options.no_truncate {
            bytes.clear();
        }
        self.live.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Handle {
            fs: self.data.clone(),
            live: self.live.clone(),
            path: path.into(),
            position: 0,
            options,
        }))
    }
    fn exists(&self, path: &str) -> FileResult<bool> {
        Ok(self.data.lock().unwrap().contains_key(path))
    }
    fn delete(&self, path: &str) -> FileResult<()> {
        self.data
            .lock()
            .unwrap()
            .remove(path)
            .map(|_| ())
            .ok_or_else(|| failure(FileErrorKind::NotFound))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }
}
impl FileHandle for Handle {
    fn read(&mut self, buffer: &mut [u8]) -> FileResult<usize> {
        if !self.options.input {
            return Err(failure(FileErrorKind::Read));
        }
        let data = self.fs.lock().unwrap();
        let bytes = &data[&self.path];
        let start = (self.position as usize).min(bytes.len());
        let n = buffer.len().min(bytes.len() - start);
        buffer[..n].copy_from_slice(&bytes[start..start + n]);
        self.position += n as u64;
        Ok(n)
    }
    fn write(&mut self, buffer: &[u8]) -> FileResult<usize> {
        if !self.options.output {
            return Err(failure(FileErrorKind::Write));
        }
        let mut data = self.fs.lock().unwrap();
        let bytes = data.get_mut(&self.path).unwrap();
        let end = self.position as usize + buffer.len();
        bytes.resize(bytes.len().max(end), 0);
        bytes[self.position as usize..end].copy_from_slice(buffer);
        self.position = end as u64;
        Ok(buffer.len())
    }
    fn position(&mut self) -> FileResult<u64> {
        Ok(self.position)
    }
    fn seek(&mut self, position: u64) -> FileResult<()> {
        self.position = position;
        Ok(())
    }
}
struct Fixture(Arc<MemoryFs>);
#[cfg(feature = "std")]
#[test]
fn engine_close_releases_active_interaction_files_before_handle_drop() {
    use parrot_scheme_rust::{Engine, EngineConfig, FiberState};
    let fs = Arc::new(MemoryFs::default());
    fs.data
        .lock()
        .unwrap()
        .insert("input".into(), b"data".to_vec());
    let mut engine = Engine::new(EngineConfig {
        filesystem: Some(fs.clone()),
        ..Default::default()
    });
    let session = engine.interaction().unwrap();
    session
        .evaluate("open.ss", "(define p (open-file-input-port \"input\"))")
        .unwrap();
    assert_eq!(fs.live.load(Ordering::SeqCst), 1);
    session.start("loop.ss", "(let loop () (loop))").unwrap();
    assert_eq!(session.pump(16).unwrap(), FiberState::Ready);
    engine.close().unwrap();
    assert_eq!(fs.live.load(Ordering::SeqCst), 0);
    assert!(session.result().is_err());
    engine.close().unwrap();
    session.close().unwrap();
    assert_eq!(fs.live.load(Ordering::SeqCst), 0);
}
impl Fixture {
    fn new() -> Self {
        Self(Arc::new(MemoryFs::default()))
    }
    fn put(&self, name: &str, bytes: &[u8]) {
        self.0
            .data
            .lock()
            .unwrap()
            .insert(name.into(), bytes.to_vec());
    }
    fn bytes(&self, name: &str) -> Vec<u8> {
        self.0.data.lock().unwrap()[name].clone()
    }
    fn vm(&self) -> Vm {
        let mut vm = Vm::default();
        vm.set_filesystem(Some(self.0.clone())).unwrap();
        vm
    }
    fn eval(&self, source: &str) -> String {
        self.vm()
            .eval(&format!("(import (rnrs)) {source}"))
            .unwrap()
            .values
            .last()
            .cloned()
            .unwrap_or_default()
    }
}
#[test]
fn exclusive_output() {
    let f = Fixture::new();
    assert_eq!(f.eval("(define p (open-file-output-port \"new\")) (put-u8 p 65) (close-port p) (file-exists? \"new\")"), "#t");
    assert_eq!(f.eval("(guard (c ((i/o-file-already-exists-error? c) (list (i/o-error? c) (string=? (i/o-error-filename c) \"new\")))) (open-output-file \"new\"))"), "(#t #t)");
    assert_eq!(f.bytes("new"), [65]);
}
#[test]
fn all_output_options() {
    let f = Fixture::new();
    for bits in 0..8 {
        for exists in [false, true] {
            let path = format!("options-{bits}-{exists}");
            if exists {
                f.put(&path, &[65, 66, 67]);
            }
            let (no_create, no_fail, no_truncate) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let options = format!(
                "(file-options{}{}{})",
                if no_create { " no-create" } else { "" },
                if no_fail { " no-fail" } else { "" },
                if no_truncate { " no-truncate" } else { "" }
            );
            let open = format!("(open-file-output-port \"{path}\" {options})");
            if no_create && !exists {
                assert_eq!(
                    f.eval(&format!(
                        "(guard (c ((i/o-file-does-not-exist-error? c) #t)) {open})"
                    )),
                    "#t"
                );
            } else if exists && !no_create && !no_fail {
                assert_eq!(
                    f.eval(&format!(
                        "(guard (c ((i/o-file-already-exists-error? c) #t)) {open})"
                    )),
                    "#t"
                );
            } else {
                assert_eq!(
                    f.eval(&format!(
                        "(define p {open}) (put-u8 p 90) (set-port-position! p 0) (port-position p)"
                    )),
                    "0"
                );
                assert_eq!(
                    f.bytes(&path),
                    if exists && no_truncate {
                        vec![90, 66, 67]
                    } else {
                        vec![90]
                    }
                );
            }
        }
    }
}
#[test]
fn input_options() {
    let f = Fixture::new();
    f.put("input", &[1, 2]);
    assert_eq!(
        f.eval("(get-bytevector-all (open-file-input-port \"input\" (file-options no-fail)))"),
        "#vu8(1 2)"
    );
    assert_eq!(f.bytes("input"), [1, 2]);
    assert_eq!(f.eval("(guard (c ((i/o-file-does-not-exist-error? c) (string=? (i/o-error-filename c) \"absent\"))) (open-file-input-port \"absent\" (file-options no-fail)))"), "#t");
    assert!(!f.0.exists("absent").unwrap());
}
#[test]
fn duplex_positions() {
    let f = Fixture::new();
    f.put("duplex", &[1, 2, 3]);
    assert_eq!(f.eval("(define p (open-file-input/output-port \"duplex\" (file-options no-create no-truncate) (buffer-mode none))) (list (binary-port? p) (input-port? p) (output-port? p) (port-has-set-port-position!? p) (port-position p) (lookahead-u8 p) (get-u8 p) (port-position p) (begin (put-u8 p 9) (set-port-position! p 1) (get-u8 p)) (get-u8 p) (eof-object? (get-u8 p)))"), "(#t #t #t #t 0 1 1 1 9 3 #t)");
    assert_eq!(f.bytes("duplex"), [1, 9, 3]);
}
#[test]
fn long_positions() {
    let f = Fixture::new();
    assert_eq!(f.eval("(define p (open-file-output-port \"seek\")) (set-port-position! p 2147483648) (list (port-position p) (guard (c ((i/o-invalid-position-error? c) (i/o-error-position c))) (set-port-position! p 1000000000000000000000000000000)) (port-position p))"), "(2147483648 1000000000000000000000000000000 2147483648)");
    assert_eq!(f.bytes("seek").len(), 0);
}
#[test]
fn unicode_transcoding() {
    let f = Fixture::new();
    assert_eq!(f.eval("(define p (open-file-output-port \"text\" (file-options) (buffer-mode block) (make-transcoder (utf-16-codec) (eol-style crlf)))) (put-string p \"A\\x1f600;\\n\") (put-datum p '(1 2)) (flush-output-port p) (list (textual-port? p) (output-port-buffer-mode p))"), "(#t block)");
    assert_eq!(f.eval("(define p (open-file-input-port \"text\" (file-options no-truncate) (buffer-mode none) (make-transcoder (utf-16-codec)))) (list (get-line p) (read p) (eof-object? (get-char p)))"), "(\"A😀\" (1 2) #t)");
    assert_eq!(
        f.bytes("text"),
        "\u{feff}A😀\r\n(1 2)"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect::<Vec<_>>()
    );
}
#[test]
fn lazy_decoding() {
    let f = Fixture::new();
    f.put("invalid", &[65, 255, 66]);
    assert_eq!(f.eval("(define p (open-file-input-port \"invalid\" (file-options) (buffer-mode none) (make-transcoder (utf-8-codec) (eol-style none) (error-handling-mode raise)))) (list (get-char p) (guard (c ((i/o-decoding-error? c) (eq? p (i/o-error-port c)))) (get-char p)) (get-char p))"), "(#\\x41 #t #\\x42)");
}
#[test]
fn transfer_ownership() {
    let f = Fixture::new();
    assert_eq!(f.eval("(define raw (open-file-output-port \"transfer\")) (define text (transcoded-port raw (native-transcoder))) (close-port raw) (display \"ok\" text) (close-port text) (guard (c ((assertion-violation? c) #t)) (put-u8 raw 1))"), "#t");
    assert_eq!(f.bytes("transfer"), b"ok");
}
#[test]
fn callback_values_and_escape() {
    let f = Fixture::new();
    assert_eq!(f.eval("(define saved #f) (let-values (((x y) (call-with-output-file \"call\" (lambda (p) (set! saved p) (display \"ok\" p) (values 7 8))))) (list x y (guard (c ((assertion-violation? c) #t)) (display \"bad\" saved))))"), "(7 8 #t)");
    assert_eq!(f.bytes("call"), b"ok");
    assert_eq!(f.eval("(define saved #f) (call/cc (lambda (leave) (call-with-input-file \"call\" (lambda (p) (set! saved p) (leave #f))))) (get-char saved)"), "#\\x6f");
}
#[test]
fn default_ports_restore() {
    let f = Fixture::new();
    f.put("first", b"1 2");
    f.put("second", b"3");
    assert_eq!(f.eval("(define original (current-input-port)) (define result (with-input-from-file \"first\" (lambda () (list (read) (with-input-from-file \"second\" (lambda () (read))) (read))))) (append result (list (eq? original (current-input-port)) (begin (guard (c (else #t)) (with-input-from-file \"first\" (lambda () (error 'test \"fail\")))) (eq? original (current-input-port))) (begin (call/cc (lambda (escape) (with-input-from-file \"first\" (lambda () (escape #f))))) (eq? original (current-input-port)))))"), "(1 3 2 #t #t #t)");
}
#[test]
fn reenter_escaped_extent() {
    let f = Fixture::new();
    f.put("resume", b"AB");
    assert_eq!(f.eval("(define original (current-input-port)) (define resume #f) (define first #f) (define second #f) (define phase 0) (let ((done (call/cc (lambda (escape) (with-input-from-file \"resume\" (lambda () (set! first (read-char)) (call/cc (lambda (k) (set! resume k) (escape #f))) (set! second (read-char)))))))) (if (= phase 0) (begin (set! phase 1) (resume #t)) (list first second (eq? original (current-input-port)))))"), "(#\\x41 #\\x42 #t)");
}
#[test]
fn output_redirection() {
    let f = Fixture::new();
    let result = f.vm().eval("(import (rnrs)) (define original (current-output-port)) (let-values (((x y) (with-output-to-file \"redirect\" (lambda () (display \"file\") (newline) (values 4 5))))) (display \"host\") (list x y (eq? original (current-output-port))))").unwrap();
    assert_eq!(result.values, ["(4 5 #t)"]);
    assert_eq!(result.output, "host");
    assert_eq!(f.bytes("redirect"), b"file\n");
}
#[test]
fn validate_before_side_effects() {
    let f = Fixture::new();
    f.put("safe", b"safe");
    for args in [
        "(file-options no-fail) 'other",
        "(file-options no-fail) 'none #t",
        "(make-enumeration '(no-fail))",
    ] {
        assert_eq!(
            f.eval(&format!(
                "(guard (c ((assertion-violation? c) #t)) (open-file-output-port \"safe\" {args}))"
            )),
            "#t"
        );
        assert_eq!(f.bytes("safe"), b"safe");
    }
    assert_eq!(
        f.eval(
            "(guard (c ((assertion-violation? c) #t)) (call-with-output-file \"not-created\" 1))"
        ),
        "#t"
    );
    assert!(!f.0.exists("not-created").unwrap());
}
#[test]
fn delete_and_exists() {
    let f = Fixture::new();
    f.put("delete", b"x");
    assert_eq!(f.eval("(list (file-exists? \"delete\") (begin (delete-file \"delete\") (file-exists? \"delete\")) (guard (c ((i/o-file-does-not-exist-error? c) #t)) (delete-file \"delete\")))"), "(#t #f #t)");
}
#[test]
fn budget_releases_handles() {
    let f = Fixture::new();
    let mut vm = Vm::new(Limits {
        instructions: 20000,
        ..Limits::default()
    })
    .unwrap();
    vm.set_filesystem(Some(f.0.clone())).unwrap();
    assert_eq!(vm.eval("(import (rnrs)) (define p (open-file-output-port \"budget\")) (put-u8 p 65) (let loop () (loop))").unwrap_err().kind.code(), "resource");
    assert_eq!(f.bytes("budget"), b"A");
    assert_eq!(f.0.live.load(Ordering::SeqCst), 0);
}
#[test]
fn returned_file_handle_is_retired() {
    let f = Fixture::new();
    f.put("owned", b"x");
    let mut vm = f.vm();
    let result = vm
        .eval("(import (rnrs)) (open-file-input-port \"owned\")")
        .unwrap();
    assert_eq!(f.0.live.load(Ordering::SeqCst), 0);
    let reader = vm.eval("(import (rnrs)) (lambda (p) (get-u8 p))").unwrap();
    let error = vm
        .call_value(&reader.objects[0], &result.objects)
        .unwrap_err();
    assert_eq!(error.kind.code(), "i/o");
}
#[test]
fn descriptor_budget_and_explicit_close() {
    let f = Fixture::new();
    assert_eq!(f.eval("(let loop ((n 0)) (if (= n 300) n (begin (close-port (open-file-output-port \"limit\" (file-options no-fail))) (loop (+ n 1)))))"), "300");
    let failure = f.vm().eval("(import (rnrs)) (let loop () (open-file-output-port \"limit\" (file-options no-fail)) (loop))").unwrap_err();
    assert_eq!(failure.kind.code(), "resource");
    assert!(failure.message.contains("Open file port limit"));
    assert_eq!(
        f.eval("(delete-file \"limit\") (file-exists? \"limit\")"),
        "#f"
    );
    assert_eq!(f.0.live.load(Ordering::SeqCst), 0);
}

#[cfg(feature = "std")]
#[test]
fn native_filesystem_adapter_roundtrip() {
    let root = std::env::temp_dir().join(format!("parrot-scheme-files-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("native");
    let _ = std::fs::remove_file(&path);
    let literal = parrot_scheme_rust::Datum::String(path.to_str().unwrap().into()).write();
    let result = Vm::default().eval(&format!("(import (rnrs)) (call-with-output-file {literal} (lambda (p) (display \"A\\x1f600;\" p))) (file-exists? {literal})")).unwrap();
    assert_eq!(result.values, ["#t"]);
    assert_eq!(std::fs::read(&path).unwrap(), "A😀".as_bytes());
    assert_eq!(
        Vm::default()
            .eval(&format!(
                "(import (rnrs)) (call-with-input-file {literal} get-string-all)"
            ))
            .unwrap()
            .values,
        ["\"A😀\""]
    );
    assert_eq!(Vm::default().eval(&format!("(import (rnrs)) (guard (c ((i/o-file-already-exists-error? c) #t)) (open-file-output-port {literal}))")).unwrap().values, ["#t"]);
    Vm::default()
        .eval(&format!("(import (rnrs)) (delete-file {literal})"))
        .unwrap();
    assert!(!path.exists());
    std::fs::remove_dir(root).unwrap();
}
