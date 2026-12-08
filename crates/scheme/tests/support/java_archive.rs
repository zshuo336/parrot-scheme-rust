use super::MemoryFs;
use parrot_scheme_rust::{
    FileError, FileErrorKind, FileHandle, FileOptions, FileResult, FileSystem, Vm,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};

/// 归档挂载时装入条目，卸载时写入 ZIP。每次重开都通过 Python 标准库重新读取磁盘文件。
struct Archive {
    root: String,
    memory: MemoryFs,
    read_only: bool,
}

impl Archive {
    fn mount(file: &Path, root: &str, read_only: bool) -> Self {
        let memory = MemoryFs::default();
        let names = invoke_zip(file, "list", "", &[]);
        for name in std::str::from_utf8(&names).unwrap().lines() {
            let data = invoke_zip(file, "read", name, &[]);
            memory.data.lock().unwrap().insert(name.into(), data);
        }
        Self {
            root: root.into(),
            memory,
            read_only,
        }
    }

    fn save(&self, file: &Path) {
        assert!(!self.read_only);
        assert_eq!(
            self.memory.live.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
        invoke_zip(file, "create", "", &[]);
        for (name, data) in self.memory.data.lock().unwrap().iter() {
            invoke_zip(file, "append", name, data);
        }
    }

    fn member(&self, name: &str) -> String {
        if name.starts_with('/') {
            name.trim_start_matches('/').into()
        } else {
            format!("{}{name}", self.root)
        }
    }

    fn vm(self: &Arc<Self>) -> Vm {
        let mut vm = Vm::default();
        vm.set_filesystem(Some(self.clone())).unwrap();
        vm
    }
}

impl FileSystem for Archive {
    fn open(&self, name: &str, options: FileOptions) -> FileResult<Box<dyn FileHandle>> {
        if self.read_only && options.output {
            return Err(FileError {
                kind: FileErrorKind::ReadOnly,
                message: "read-only archive".into(),
            });
        }
        self.memory.open(&self.member(name), options)
    }
    fn exists(&self, name: &str) -> FileResult<bool> {
        self.memory.exists(&self.member(name))
    }
    fn delete(&self, name: &str) -> FileResult<()> {
        if self.read_only {
            return Err(FileError {
                kind: FileErrorKind::ReadOnly,
                message: "read-only archive".into(),
            });
        }
        self.memory.delete(&self.member(name))
    }
}

fn invoke_zip(file: &Path, operation: &str, name: &str, data: &[u8]) -> Vec<u8> {
    let mut child = Command::new("python3")
        .args(["-I", "-c", include_str!("archive_fixture.py")])
        .arg(file)
        .args([operation, name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("ZIP 合同测试需要 Python 3 标准库");
    child.stdin.take().unwrap().write_all(data).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

struct ZipFile(PathBuf);
impl ZipFile {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("parrot-archive-{tag}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("fixture.zip");
        invoke_zip(&file, "create", "", &[]);
        Self(file)
    }
}
impl Drop for ZipFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_dir(self.0.parent().unwrap());
    }
}

#[test]
fn archive_working_directory_resolves_reads_writes_and_missing_names_across_phases() {
    let file = ZipFile::new("phases");
    invoke_zip(&file.0, "append", "project/input", b"41");
    let archive = Arc::new(Archive::mount(&file.0, "project/", false));
    let program = r#"(import (rnrs) (rnrs eval))
        (define-syntax load-input (lambda (s) (syntax-case s () ((k)
          (datum->syntax #'k (call-with-input-file "input" read))))))
        (call-with-output-file "sum" (lambda (p) (write (+ 1 (load-input)) p)))
        (list (call-with-input-file "/project/sum" read)
          (eval '(file-exists? "sum") (environment '(rnrs)))
          (guard (c ((i/o-file-does-not-exist-error? c) (i/o-error-filename c)))
            (open-input-file "absent")))"#;
    assert_eq!(
        archive
            .vm()
            .eval_named("archive.ss", program)
            .unwrap()
            .values,
        [r#"(42 #t "absent")"#]
    );
    archive.save(&file.0);
    drop(archive);
    assert_eq!(invoke_zip(&file.0, "read", "project/sum", &[]), b"42");
}

#[test]
fn zip_output_and_duplex_preserve_existing_bytes_with_no_truncate() {
    let file = ZipFile::new("overwrite");
    for name in ["out", "duplex"] {
        invoke_zip(&file.0, "append", name, b"file");
    }
    let archive = Arc::new(Archive::mount(&file.0, "", false));
    let mut vm = archive.vm();
    for (direction, name) in [("output", "out"), ("input/output", "duplex")] {
        let program = format!(
            r#"(import (rnrs))
            (define p (open-file-{direction}-port "{name}" (file-options no-create no-truncate)))
            (set-port-position! p 1) (put-u8 p 65) (close-port p)
            (call-with-input-file "{name}" get-string-all)"#
        );
        assert_eq!(
            vm.eval_named("update.ss", &program).unwrap().values,
            [r#""fAle""#]
        );
    }
    drop(vm);
    archive.save(&file.0);
    drop(archive);
    for name in ["out", "duplex"] {
        assert_eq!(invoke_zip(&file.0, "read", name, &[]), b"fAle");
    }
}

#[test]
fn read_only_archive_conditions_distinguish_open_and_delete() {
    let file = ZipFile::new("read-only");
    invoke_zip(&file.0, "append", "project/data", b"42");
    let archive = Arc::new(Archive::mount(&file.0, "project/", true));
    let program = r#"(import (rnrs))
        (define (observed operation)
          (guard (c ((i/o-filename-error? c)
                     (list (i/o-file-is-read-only-error? c) (i/o-file-protection-error? c)
                           (i/o-error-filename c))))
            (operation "data") #f))
        (list (call-with-input-file "data" read)
          (observed open-output-file)
          (observed (lambda (s) (open-file-input/output-port s (file-options no-create))))
          (observed delete-file))"#;
    assert_eq!(
        archive.vm().eval(program).unwrap().values,
        [r#"(42 (#t #t "data") (#t #t "data") (#f #t "data"))"#]
    );
    assert_eq!(invoke_zip(&file.0, "read", "project/data", &[]), b"42");
}
