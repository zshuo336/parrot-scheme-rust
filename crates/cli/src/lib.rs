use parrot_scheme_rust::{Error, ErrorKind, HostIo, HostStream, Limits, Result, Vm};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
const MAX_SOURCE: usize = 1 << 20;
pub mod api_catalog;
mod diagnostics;
pub mod formatter;
pub mod json_io;
pub mod language_document;
pub mod language_server;
mod repl;
enum Program {
    Help,
    Repl(bool),
    File(String),
    Eval(String),
    Stdin,
    Api,
    Instructions,
    LanguageServer,
    Format { path: String, check: bool },
    Inspect { path: String, mode: String },
}
struct Options {
    limits: Limits,
    libraries: Vec<PathBuf>,
    program: Program,
    arguments: Vec<String>,
}
fn options(args: &[String]) -> Result<Options> {
    if args.len() == 1
        && matches!(
            args[0].as_str(),
            "--api-json" | "--lsp" | "--instructions-json"
        )
    {
        return Ok(Options {
            limits: Limits::default(),
            libraries: vec![],
            program: if args[0] == "--lsp" {
                Program::LanguageServer
            } else if args[0] == "--instructions-json" {
                Program::Instructions
            } else {
                Program::Api
            },
            arguments: vec![],
        });
    }
    let mut limits = Limits {
        instructions: 10_000_000,
        ..Default::default()
    };
    let mut libraries = Vec::new();
    let mut index = 0;
    let mut literal = false;
    let mut repl = None;
    let mut format_mode = None;
    while let Some(arg) = args.get(index) {
        if !literal && arg == "--help" {
            return Ok(Options {
                limits,
                libraries,
                program: Program::Help,
                arguments: vec![],
            });
        } else if !literal
            && matches!(
                arg.as_str(),
                "--format" | "--check-format" | "--check" | "--macroexpand" | "--disassemble"
            )
        {
            if format_mode.replace(arg.clone()).is_some() {
                return Err(Error::new(ErrorKind::Range, "Conflicting tool modes"));
            }
        } else if !literal && matches!(arg.as_str(), "--repl" | "--no-prompt") {
            repl = Some(repl.unwrap_or(true) && arg != "--no-prompt");
        } else if !literal && matches!(arg.as_str(), "--instruction-budget" | "--work-budget") {
            index += 1;
            let value = args
                .get(index)
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|n| *n > 0)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Range,
                        format!("{arg} requires a positive signed 64-bit integer"),
                    )
                })? as u64;
            if arg == "--instruction-budget" {
                limits.instructions = value;
            } else {
                limits.resources.work_units = value;
            }
        } else if !literal && arg == "--library" {
            index += 1;
            if libraries.len() >= 256 {
                return Err(Error::new(ErrorKind::Range, "At most 256 library sources"));
            }
            libraries.push(PathBuf::from(args.get(index).ok_or_else(|| {
                Error::new(ErrorKind::Range, "--library requires a file")
            })?));
        } else if !literal && arg == "--" {
            literal = true;
        } else if !literal && arg == "-e" {
            if repl.is_some() || format_mode.is_some() {
                return Err(Error::new(
                    ErrorKind::Range,
                    "REPL does not accept a program",
                ));
            }
            let source = args
                .get(index + 1)
                .ok_or_else(|| Error::new(ErrorKind::Range, "-e requires source"))?
                .clone();
            let mut arguments = vec!["<eval>".into()];
            arguments.extend_from_slice(&args[index + 2..]);
            return Ok(Options {
                limits,
                libraries,
                program: Program::Eval(source),
                arguments,
            });
        } else if arg == "-" {
            if repl.is_some() {
                return Err(Error::new(
                    ErrorKind::Range,
                    "REPL does not accept a program",
                ));
            }
            let mut arguments = vec![arg.clone()];
            arguments.extend_from_slice(&args[index + 1..]);
            return Ok(Options {
                limits,
                libraries,
                program: if let Some(mode) = format_mode {
                    if index + 1 != args.len() {
                        return Err(Error::new(
                            ErrorKind::Range,
                            "Tools do not accept program arguments",
                        ));
                    }
                    tool_program("-".into(), mode)
                } else {
                    Program::Stdin
                },
                arguments,
            });
        } else if !literal && arg.starts_with("--") {
            return Err(Error::new(
                ErrorKind::Range,
                format!("Unknown option: {arg}"),
            ));
        } else {
            if repl.is_some() {
                return Err(Error::new(
                    ErrorKind::Range,
                    "REPL does not accept a program",
                ));
            }
            return Ok(Options {
                limits,
                libraries,
                program: if let Some(mode) = format_mode {
                    if index + 1 != args.len() {
                        return Err(Error::new(
                            ErrorKind::Range,
                            "Tools do not accept program arguments",
                        ));
                    }
                    tool_program(arg.clone(), mode)
                } else {
                    Program::File(arg.clone())
                },
                arguments: args[index..].to_vec(),
            });
        }
        index += 1;
    }
    if format_mode.is_some() {
        return Err(Error::new(
            ErrorKind::Range,
            "Formatting requires a source file",
        ));
    }
    Ok(Options {
        limits,
        libraries,
        program: Program::Repl(repl.unwrap_or(true)),
        arguments: vec!["<stdin>".into()],
    })
}
fn tool_program(path: String, mode: String) -> Program {
    if matches!(mode.as_str(), "--format" | "--check-format") {
        Program::Format {
            path,
            check: mode == "--check-format",
        }
    } else {
        Program::Inspect { path, mode }
    }
}
fn read_source(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).map_err(Error::host)?;
    if !file.metadata().map_err(Error::host)?.is_file() {
        return Err(Error::new(ErrorKind::Io, "Source must be a regular file"));
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take((MAX_SOURCE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(Error::host)?;
    decode(bytes)
}
fn decode(bytes: Vec<u8>) -> Result<String> {
    if bytes.len() > MAX_SOURCE {
        return Err(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
    }
    String::from_utf8(bytes).map_err(|_| Error::new(ErrorKind::Reader, "Invalid UTF-8 source"))
}
fn stdin_source(host: &dyn HostIo) -> Result<String> {
    let mut bytes = Vec::new();
    loop {
        let mut buffer = [0; 4096];
        let count = host.read(&mut buffer).map_err(|cause| {
            let mut error = Error::new(ErrorKind::Io, "Standard input read failed");
            error.set_boxed_cause(cause);
            error
        })?;
        if count > buffer.len() {
            return Err(Error::new(
                ErrorKind::Io,
                "Invalid standard input byte count",
            ));
        }
        if count == 0 {
            return decode(bytes);
        }
        bytes.extend_from_slice(&buffer[..count]);
        if bytes.len() > MAX_SOURCE {
            return Err(Error::new(ErrorKind::Resource, "Source exceeds byte limit"));
        }
    }
}
fn boxed_host_error(cause: Box<dyn std::error::Error + Send + Sync>) -> Error {
    let mut error = Error::new(ErrorKind::Io, "Standard stream operation failed");
    error.set_boxed_cause(cause);
    error
}
fn library_sources(paths: &[PathBuf], source: &str) -> Result<BTreeMap<String, String>> {
    let mut sources = BTreeMap::new();
    let mut total = source.encode_utf16().count();
    for path in paths {
        let path = path.canonicalize().map_err(Error::host)?;
        let name = path.to_string_lossy().into_owned();
        if sources.contains_key(&name) {
            return Err(Error::new(ErrorKind::Library, "Duplicate library file"));
        }
        let text = read_source(&path)?;
        total += text.encode_utf16().count();
        if total > 16_777_216 {
            return Err(Error::new(
                ErrorKind::Resource,
                "Total source size limit exceeded",
            ));
        }
        sources.insert(name, text);
    }
    Ok(sources)
}
fn execute(options: Options, host: Arc<dyn HostIo>) -> Result<i32> {
    if matches!(options.program, Program::Help) {
        host.write(
            HostStream::Output,
            concat!(
                "用法: parrot-scheme-rust [--repl] [--no-prompt] [--library 库.sls]...\n",
                "      parrot-scheme-rust [--library 库.sls]... [--] 程序.ss [参数...]\n",
                "      -e 表达式 | -  执行表达式或标准输入\n",
                "      --instruction-budget 正整数 | --work-budget 正整数\n",
                "      --format 文件 | --check-format 文件\n",
                "      --check 文件 | --macroexpand 文件 | --disassemble 文件\n",
                "      --instructions-json | --api-json | --lsp\n",
            )
            .as_bytes(),
        )
        .map_err(boxed_host_error)?;
        host.flush(HostStream::Output).map_err(boxed_host_error)?;
        return Ok(0);
    }
    if matches!(options.program, Program::Instructions) {
        let instructions=parrot_scheme_rust::instruction_set().iter().map(|entry|serde_json::json!({"opcode":entry.opcode,"operand":entry.operand,"input":entry.input,"output":entry.output,"control":entry.control,"runtimeChecks":entry.runtime_checks,"capability":entry.capability})).collect::<Vec<_>>();
        let contract = serde_json::json!({"version":parrot_scheme_rust::INSTRUCTION_SET_VERSION,"externalBytecodeLoading":false,"capabilityPolicy":"dynamic-target-at-host-boundary","instructions":instructions});
        host.write(HostStream::Output, format!("{contract}\n").as_bytes())
            .map_err(boxed_host_error)?;
        host.flush(HostStream::Output).map_err(boxed_host_error)?;
        return Ok(0);
    }
    if matches!(options.program, Program::Api) {
        let text = api_catalog::ApiCatalog::new()
            .map_err(Error::host)?
            .json()
            .to_string()
            + "\n";
        host.write(HostStream::Output, text.as_bytes())
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
        host.flush(HostStream::Output)
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
        return Ok(0);
    }
    if matches!(options.program, Program::LanguageServer) {
        struct Input(Arc<dyn HostIo>);
        impl std::io::Read for Input {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let count = self.0.read(buffer).map_err(std::io::Error::other)?;
                if count > buffer.len() {
                    return Err(std::io::Error::other("Invalid standard input byte count"));
                }
                Ok(count)
            }
        }
        struct Output(Arc<dyn HostIo>);
        impl std::io::Write for Output {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0
                    .write(HostStream::Output, bytes)
                    .map_err(std::io::Error::other)?;
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.0
                    .flush(HostStream::Output)
                    .map_err(std::io::Error::other)
            }
        }
        return language_server::LanguageServer::new(Input(host.clone()), Output(host))
            .map_err(Error::host)?
            .run()
            .map_err(Error::host);
    }
    let (name, source) = match &options.program {
        Program::File(path) | Program::Format { path, .. } | Program::Inspect { path, .. } => {
            let source = if path == "-" && !matches!(options.program, Program::File(_)) {
                stdin_source(host.as_ref())?
            } else {
                read_source(Path::new(path))?
            };
            (path.clone(), source)
        }
        Program::Eval(source) => ("<eval>".into(), source.clone()),
        Program::Stdin => ("<stdin>".into(), stdin_source(host.as_ref())?),
        _ => (String::new(), String::new()),
    };
    let libraries = library_sources(&options.libraries, &source)?;
    if let Program::Format { path, check } = &options.program {
        let formatted = formatter::format_source(path, &source)?;
        if *check {
            return Ok(i32::from(formatted != source));
        }
        let failure = |cause: Box<dyn std::error::Error + Send + Sync>| {
            let mut error = Error::new(ErrorKind::Io, "Formatted output failed");
            error.set_boxed_cause(cause);
            error
        };
        host.write(HostStream::Output, formatted.as_bytes())
            .map_err(failure)?;
        host.flush(HostStream::Output).map_err(failure)?;
        return Ok(0);
    }
    if let Program::Inspect { path, mode } = &options.program {
        let inspected = parrot_scheme_rust::CompilationInspector::compile_for_host(
            path,
            &source,
            &libraries,
            options.limits,
            Default::default(),
            mode == "--disassemble",
            host.line_separator(),
        )?;
        if mode == "--macroexpand" {
            host.write(
                HostStream::Output,
                format!("{}\n", inspection_json(&inspected)).as_bytes(),
            )
            .map_err(boxed_host_error)?;
        } else if mode == "--disassemble" {
            for line in inspected.bytecode() {
                host.write(HostStream::Output, format!("{line}\n").as_bytes())
                    .map_err(boxed_host_error)?;
            }
            if inspected.truncated {
                return Err(Error::new(
                    ErrorKind::Resource,
                    "反汇编输出超过限制，未生成完整结果",
                ));
            }
            host.write(HostStream::Error, inspected.transformer_output.as_bytes())
                .map_err(boxed_host_error)?;
        } else {
            host.write(
                HostStream::Output,
                format!(
                    "编译检查通过；程序正文未运行，转换器可能已执行\n{}",
                    inspected.transformer_output
                )
                .as_bytes(),
            )
            .map_err(boxed_host_error)?;
        }
        host.flush(HostStream::Output).map_err(boxed_host_error)?;
        host.flush(HostStream::Error).map_err(boxed_host_error)?;
        return Ok(0);
    }
    if let Program::Repl(prompts) = options.program {
        return repl::run(libraries, host, prompts, options.limits);
    }
    let mut vm = Vm::with_host_line_separator(
        options.limits,
        Default::default(),
        None,
        host.line_separator(),
    )?;
    vm.set_host_io(Some(host.clone()))?;
    vm.set_command_line(options.arguments)?;
    for (name, source) in libraries {
        vm.add_library_source_named(&name, &source)?;
    }
    let result = vm.eval_named(&name, &source)?;
    if let Some(status) = result.exit_status {
        return Ok(status);
    }
    for value in result.printed_values() {
        let value = value?;
        host.write(HostStream::Output, format!("{value}\n").as_bytes())
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
    }
    host.flush(HostStream::Output)
        .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
    Ok(0)
}
fn inspection_json(result: &parrot_scheme_rust::Inspection) -> serde_json::Value {
    fn span(span: Option<&parrot_scheme_rust::SourceSpan>) -> serde_json::Value {
        span.map(|span|serde_json::json!({"name":span.name.as_str(),"startByte":span.start_byte,"endByte":span.end_byte,"line":span.line,"column":span.column,"sourceSha256":span.source.as_ref().map(|id|&id.sha256)})).unwrap_or(serde_json::Value::Null)
    }
    let steps=result.steps().iter().map(|step|serde_json::json!({"keyword":step.keyword,"input":step.input,"output":step.output,"invocation":span(step.invocation.as_ref()),"definition":span(step.definition.as_ref()),"identifiers":step.identifiers().iter().map(|id|serde_json::json!({"name":id.name,"referenceIdentity":id.reference_identity,"bindingIdentity":id.binding_identity})).collect::<Vec<_>>()})).collect::<Vec<_>>();
    serde_json::json!({"sourceSha256":result.source_sha256,"truncated":result.truncated,"transformerOutput":result.transformer_output,"representation":"expansion-observation-with-hygiene-identities","steps":steps})
}
/// CLI 与嵌入式调用共用的入口。宿主流保持借用语义，全部写入错误影响退出码。
pub fn run(arguments: &[String], host: Arc<dyn HostIo>) -> i32 {
    let options = match options(arguments) {
        Ok(options) => options,
        Err(error) => {
            let _ = host.write(
                HostStream::Error,
                format!(
                    "{error}\n用法: parrot-scheme-rust [--library 库.sls] [--] 程序.ss [参数...]\n"
                )
                .as_bytes(),
            );
            return 2;
        }
    };
    let source_first = !matches!(options.program, Program::Stdin);
    match execute(options, host.clone()) {
        Ok(status) => status,
        Err(error) => {
            let _ = host.write(
                HostStream::Error,
                diagnostics::render(&error, source_first).as_bytes(),
            );
            1
        }
    }
}
