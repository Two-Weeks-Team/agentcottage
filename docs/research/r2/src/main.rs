mod model;
#[cfg(test)]
mod resilient;
mod run;
mod score;

use model::{Case, CaseRun, Label, Manifest, SCHEMA};
use serde::{Serialize, de::DeserializeOwned};
use std::{fs::File, io, process::ExitCode};

#[cfg(test)]
mod tests;

fn read<T: DeserializeOwned>(path: &str) -> Result<Vec<T>, String> {
    let file = File::open(path).map_err(|error| format!("{path}: {error}"))?;
    let manifest: Manifest<T> =
        serde_json::from_reader(file).map_err(|error| format!("{path}: {error}"))?;
    if manifest.schema != SCHEMA {
        return Err(format!("{path}: expected schema {SCHEMA}"));
    }
    Ok(manifest.rows)
}

fn emit(output: &impl Serialize) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, output).map_err(|error| error.to_string())?;
    use io::Write;
    writeln!(stdout).map_err(|error| error.to_string())
}

fn execute(args: &[String]) -> Result<u8, String> {
    match args {
        [command, cases] if command == "run" => {
            let cases: Vec<Case> = read(cases)?;
            model::validate_cases(&cases)?;
            emit(&Manifest {
                schema: SCHEMA.into(),
                rows: cases.iter().map(run::case).collect(),
            })?;
            Ok(0)
        }
        [command, cases, labels, traces]
            if command == "score" || command == "score-development" =>
        {
            let cases: Vec<Case> = read(cases)?;
            let labels: Vec<Label> = read(labels)?;
            let traces: Vec<CaseRun> = read(traces)?;
            let report = score::report(&cases, &labels, &traces, command == "score-development")?;
            emit(&report)?;
            Ok(u8::from(!report.passed))
        }
        _ => Err(
            "usage: run CASES | score CASES ORACLE TRACES | score-development CASES ORACLE TRACES"
                .into(),
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
