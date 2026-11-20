use std::{
    io::Write,
    process::{Command, Stdio},
};
fn run(source: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_parrot-scheme-rust"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
#[test]
fn stdin_output_and_result() {
    let r = run("(display \"结果:\") (+ 20 22)");
    assert!(r.status.success());
    assert_eq!(String::from_utf8(r.stdout).unwrap(), "结果:42\n");
    assert!(r.stderr.is_empty());
}
#[test]
fn error_retains_prior_output() {
    let r = run("(display \"before\") (/ 1 0)");
    assert_eq!(r.status.code(), Some(1));
    assert_eq!(r.stdout, b"before");
    assert!(String::from_utf8(r.stderr).unwrap().starts_with("numeric:"));
}
#[test]
fn scheme_exit_status() {
    let r = run("(display \"done\") (exit 7)");
    assert_eq!(r.status.code(), Some(7));
    assert_eq!(r.stdout, b"done");
}
