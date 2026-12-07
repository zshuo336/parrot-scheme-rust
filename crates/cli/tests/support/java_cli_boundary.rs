use super::*;

#[test]
fn help_stops_option_processing_and_reports_output_failure() {
    let streams = Arc::<Streams>::default();
    assert_eq!(
        streams.run(&["--library", "missing.sls", "--help", "--unknown"]),
        0
    );
    assert!(streams.output().contains("用法:"));
    assert!(streams.output().contains("--macroexpand"));
    assert!(streams.errors().is_empty());
    let broken = Arc::new(Streams {
        broken: true,
        ..Default::default()
    });
    assert_eq!(broken.run(&["--help"]), 1);
}

#[test]
fn no_prompt_remains_disabled_after_later_repl_flags() {
    for arguments in [
        vec!["--no-prompt", "--repl"],
        vec!["--repl", "--no-prompt"],
        vec!["--no-prompt", "--repl", "--repl"],
    ] {
        let streams = Arc::new(Streams {
            input: Mutex::new(Cursor::new(b"42\n:quit\n".to_vec())),
            ..Default::default()
        });
        assert_eq!(streams.run(&arguments), 0);
        assert_eq!(streams.output(), "42\n");
        assert!(streams.errors().is_empty());
    }
}

#[test]
fn short_hyphen_paths_and_post_program_options_are_literal() {
    let fixture = Packaged::new();
    fixture.source("-source.ss", "42\n");
    fixture.source("--source.ss", "42\n");
    for arguments in [
        vec!["-source.ss"],
        vec!["--", "--source.ss"],
        vec!["-source.ss", "--help"],
    ] {
        fixture.execute(0, "", "", "42\n", &arguments, &[], &[]);
    }
}

#[test]
fn the_257th_library_is_a_usage_error_before_file_access() {
    let streams = Arc::<Streams>::default();
    let mut arguments = vec![];
    for _ in 0..257 {
        arguments.extend(["--library", "missing.sls"]);
    }
    arguments.push("--no-prompt");
    assert_eq!(streams.run(&arguments), 2);
    assert!(streams.errors().contains("256"));
}

#[test]
fn all_file_tool_modes_validate_missing_and_duplicate_libraries() {
    let directory = Directory::new();
    let source = directory.file("value.ss", "42\n");
    let library = directory.file(
        "library.sls",
        "(library (boundary) (export) (import (rnrs)))",
    );
    for mode in [
        "--format",
        "--check-format",
        "--check",
        "--macroexpand",
        "--disassemble",
    ] {
        for arguments in [
            vec!["--library", "missing.sls", mode, &source],
            vec!["--library", &library, "--library", &library, mode, &source],
        ] {
            let streams = Arc::<Streams>::default();
            assert_eq!(streams.run(&arguments), 1, "{mode}");
            assert!(streams.output().is_empty());
            assert!(!streams.errors().is_empty());
        }
    }
}

#[test]
fn total_source_quota_includes_the_program_at_the_exact_boundary() {
    let directory = Directory::new();
    let empty = directory.file("empty.ss", "");
    let value = directory.file("value.ss", "42\n");
    let library_text = format!(";{}\n", " ".repeat(1_048_574));
    let paths = (0..16)
        .map(|index| directory.file(&format!("library-{index}.sls"), &library_text))
        .collect::<Vec<_>>();
    let mut arguments = vec![];
    for path in &paths {
        arguments.extend(["--library", path.as_str()]);
    }
    arguments.extend(["--format", &empty]);
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&arguments), 0, "{}", streams.errors());
    assert!(streams.output().is_empty());
    *arguments.last_mut().unwrap() = &value;
    let streams = Arc::<Streams>::default();
    assert_eq!(streams.run(&arguments), 1);
    assert!(
        streams
            .errors()
            .contains("Total source size limit exceeded")
    );
    assert!(streams.output().is_empty());
}
