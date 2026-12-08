use super::Directory;
use parrot_scheme_rust::SourceIdentity;
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write, process::Command};

const HELPERS: [&str; 6] = [
    "(rnrs)",
    "(rnrs eval)",
    "(rnrs r5rs)",
    "(rnrs mutable-pairs)",
    "(rnrs mutable-strings)",
    "(for (rnrs) expand)",
];

// 每组源码的 SHA-256 来自 JVM 上游生成器。该校验也覆盖导入的阶段及前缀。
fn check_mode(mode: &str) {
    let expressions: BTreeMap<String, String> =
        serde_json::from_str(include_str!("r6rs-calls/expressions.json")).unwrap();
    let programs: Vec<Value> =
        serde_json::from_str(include_str!("r6rs-calls/programs.json")).unwrap();
    assert_eq!(expressions.len(), 614);
    let mut calls = 0;
    let mut programs_run = 0;
    for group in programs.iter().filter(|g| g["mode"] == mode) {
        let library = group["library"].as_str().unwrap();
        let versioned = format!("{} (6))", library.strip_suffix(')').unwrap());
        let target = if mode == "direct" {
            versioned
        } else {
            format!("(prefix {versioned} target:)")
        };
        let library_import = format!("(for {target} run expand)");
        let imports: Vec<_> = HELPERS
            .into_iter()
            .chain([library_import.as_str()])
            .collect();
        let mut source = format!("#!r6rs\n(import {})\n", imports.join(" "));
        if mode == "eval" {
            writeln!(
                source,
                "(define test-env (environment '{}))",
                imports.join(" '")
            )
            .unwrap();
        }
        let abnormal = group["abnormal"].as_bool().unwrap();
        let mut expected = String::new();
        for subject in group["names"].as_array().unwrap() {
            let name = subject.as_str().unwrap();
            let binding = if mode == "direct" {
                name.to_string()
            } else {
                format!("target:{name}")
            };
            let raw = if abnormal {
                assert_eq!(name, "exit");
                "(subject #f)"
            } else {
                &expressions[name]
            };
            let mut call = raw.replace("(subject", &format!("({binding}"));
            if mode == "eval" {
                call = format!("(eval '{call} test-env)");
            }
            if name == "exit" {
                writeln!(source, "(display \"before-exit\") (newline)\n{call}\n(display \"after-exit\") (newline)").unwrap();
                expected.push_str("before-exit\n");
            } else {
                writeln!(source, "(display \"{name} \")").unwrap();
                writeln!(source, "(write (guard (c (else (list 'exception (if (message-condition? c) (condition-message c) #f)))) {call})) (newline)").unwrap();
                writeln!(expected, "{name} #t").unwrap();
            }
            calls += 1;
        }
        let id = SourceIdentity::text("program.sps", &source);
        assert_eq!(id.sha256, group["sha256"], "{library} {mode}");
        let dir = Directory::new();
        dir.file("input.txt", "A\n");
        let path = dir.file("program.sps", source);
        let out = Command::new(env!("CARGO_BIN_EXE_parrot-scheme-rust"))
            .arg(path)
            .env("PARROT_SCHEME_LINE_SEPARATOR", "\n")
            .current_dir(&dir.0)
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        let status = out.status.code().expect("CLI 应正常退出");
        assert!(
            if abnormal { status > 0 } else { status == 0 },
            "{library} {mode} {status} {stderr}"
        );
        assert!(stderr.is_empty(), "{library} {mode} {stderr}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            expected,
            "{library} {mode}"
        );
        programs_run += 1;
    }
    assert_eq!((programs_run, calls), (88, 1269));
}

#[test]
fn direct_calls_cover_all_standard_procedure_exports() {
    check_mode("direct");
}
#[test]
fn prefixed_calls_cover_all_standard_procedure_exports() {
    check_mode("prefix");
}
#[test]
fn eval_calls_cover_all_standard_procedure_exports() {
    check_mode("eval");
}
