use parrot_scheme_rust::{Engine, EngineConfig};
use std::{env, error::Error, path::Path, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [directory, stage, run, rest @ ..] = args.as_slice() else {
        return Err("expected data directory, stage, run ID and optional CLI path".into());
    };
    let stage: usize = stage.parse()?;
    if !(1..=3).contains(&stage)
        || run.is_empty()
        || !run
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err("invalid stage or run ID".into());
    }
    let input = if stage == 1 {
        "'()".to_owned()
    } else {
        format!("(call-with-input-file \"state-{}.ss\" read)", stage - 1)
    };
    let source = format!(
        "(import (rnrs)) (define previous {input}) \
         (define state (cons (list \"{run}\" {stage}) previous)) \
         (call-with-output-file \"state-{stage}.ss\" (lambda (port) (write state port))) state"
    );
    let value = match rest {
        [] => {
            let config = EngineConfig::default().with_working_directory(Path::new(directory))?;
            let result = Engine::new(config).evaluate_named("upgrade.ss", &source)?;
            if !result.output.is_empty() || result.values.len() != 1 {
                return Err("unexpected output or value count".into());
            }
            result.values[0].clone()
        }
        [cli] => {
            let result = Command::new(cli)
                .current_dir(directory)
                .args(["-e", &source])
                .output()?;
            if !result.status.success() || !result.stderr.is_empty() {
                return Err(format!(
                    "CLI {}: {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                )
                .into());
            }
            String::from_utf8(result.stdout)?
                .strip_suffix('\n')
                .ok_or("missing newline")?
                .to_owned()
        }
        _ => return Err("too many arguments".into()),
    };
    let history: Vec<_> = (1..=stage)
        .rev()
        .map(|n| format!("(\"{run}\" {n})"))
        .collect();
    if value != format!("({})", history.join(" ")) {
        return Err(format!("unexpected state {value}").into());
    }
    println!("{value}");
    Ok(())
}
