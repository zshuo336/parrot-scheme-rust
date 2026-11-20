use parrot_scheme_rust::{Error, ErrorKind, HostIo, HostStream, Limits, Result, Vm};
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
const MAX_SOURCE: usize = 1 << 20;
mod repl;
enum Program {
    Repl(bool),
    File(String),
    Eval(String),
    Stdin,
}
struct Options {
    libraries: Vec<PathBuf>,
    program: Program,
    arguments: Vec<String>,
}
fn options(args: &[String]) -> Result<Options> {
    let mut libraries = Vec::new();
    let mut index = 0;
    let mut literal = false;
    let mut repl = None;
    while let Some(arg) = args.get(index) {
        if !literal && matches!(arg.as_str(), "--repl" | "--no-prompt") {
            repl = Some(arg != "--no-prompt");
        } else if !literal && arg == "--library" {
            index += 1;
            libraries.push(PathBuf::from(args.get(index).ok_or_else(|| {
                Error::new(ErrorKind::Range, "--library requires a file")
            })?));
        } else if !literal && arg == "--" {
            literal = true;
        } else if !literal && arg == "-e" {
            if repl.is_some() {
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
                libraries,
                program: Program::Stdin,
                arguments,
            });
        } else if !literal && arg.starts_with('-') {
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
                libraries,
                program: Program::File(arg.clone()),
                arguments: args[index..].to_vec(),
            });
        }
        index += 1;
    }
    Ok(Options {
        libraries,
        program: Program::Repl(repl.unwrap_or(true)),
        arguments: vec!["<stdin>".into()],
    })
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
            error.cause = Some(Arc::from(cause));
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
fn execute(options: Options, host: Arc<dyn HostIo>) -> Result<i32> {
    if let Program::Repl(prompts) = options.program {
        return repl::run(&options.libraries, host, prompts);
    }
    let mut vm = Vm::new(Limits {
        instructions: 10_000_000,
        ..Limits::default()
    })?;
    vm.set_host_io(Some(host.clone()))?;
    vm.set_command_line(options.arguments)?;
    let mut seen = BTreeSet::new();
    for library in options.libraries {
        let path = library.canonicalize().map_err(Error::host)?;
        if !seen.insert(path.clone()) {
            return Err(Error::new(ErrorKind::Library, "Duplicate library file"));
        }
        vm.add_library_source(&read_source(&path)?)?;
    }
    let (name, source) = match options.program {
        Program::File(path) => {
            let source = read_source(Path::new(&path))?;
            (path, source)
        }
        Program::Eval(source) => ("<eval>".into(), source),
        Program::Stdin => ("<stdin>".into(), stdin_source(host.as_ref())?),
        Program::Repl(_) => unreachable!(),
    };
    let result = vm.eval_named(&name, &source)?;
    if let Some(status) = result.exit_status {
        return Ok(status);
    }
    for value in result.values {
        host.write(HostStream::Output, format!("{value}\n").as_bytes())
            .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
    }
    host.flush(HostStream::Output)
        .map_err(|e| Error::new(ErrorKind::Io, e.to_string()))?;
    Ok(0)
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
    match execute(options, host.clone()) {
        Ok(status) => status,
        Err(error) => {
            let _ = host.write(
                HostStream::Error,
                format!("{error} [{}]\n", error.kind.code()).as_bytes(),
            );
            1
        }
    }
}
