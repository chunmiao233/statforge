#![allow(dead_code, unused_imports)]
mod aggregate;
mod api;
mod cli;
mod error;
mod output;
mod query;
mod svg;
mod themes;
mod types;
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};
#[tokio::main]
async fn main() -> ExitCode {
    let read_secret = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let outcome = match cli::parse_from(env::args_os()) {
        Ok(outcome) => outcome,
        Err(error) => return fail(&error, read_secret(types::DEFAULT_TOKEN_ENV).as_deref()),
    };
    let secret = read_secret(match &outcome {
        cli::ParseOutcome::Command(command) => command.options.token_env.as_str(),
        _ => types::DEFAULT_TOKEN_ENV,
    });
    let result = match outcome {
        cli::ParseOutcome::Help(text) | cli::ParseOutcome::Version(text) => write_stdout(&text),
        cli::ParseOutcome::Command(command) => generate(*command, secret.as_deref()).await,
    };
    result.map_or_else(|e| fail(&e, secret.as_deref()), |()| ExitCode::SUCCESS)
}
async fn generate(command: cli::ParsedCommand, secret: Option<&str>) -> error::Result<()> {
    let cfg = command.options;
    let client = api::GitHubClient::from_env(&cfg.token_env, cfg.timeout.as_secs())?;
    let agg = aggregate::aggregate_card(&client, &cfg).await?;
    output::write_svg(&cfg.output, &svg::render_card(&agg.data, &cfg)?, cfg.force)?;
    for warning in command.warnings.iter().chain(&agg.warnings) {
        writeln!(io::stderr(), "{}", warning.render_with_secret(secret))
            .map_err(|issue| error::Error::io(format!("cannot write stderr: {issue}")))?;
    }
    let line = error::redact_text(&format!("Generated {}\n", cfg.output.display()), secret);
    write_stdout(&line)
}
fn fail(problem: &error::StatforgeError, secret: Option<&str>) -> ExitCode {
    let _ = writeln!(io::stderr(), "{}", problem.render_with_secret(secret));
    ExitCode::from(problem.exit_code() as u8)
}
fn write_stdout(text: &str) -> error::Result<()> {
    write!(io::stdout(), "{text}")
        .and_then(|()| io::stdout().flush())
        .map_err(|issue| error::Error::io(format!("cannot write stdout: {issue}")))
}
