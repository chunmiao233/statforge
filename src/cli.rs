use crate::error::{Error, Result, Warning};
use crate::output::validate_output;
use crate::query::{
    parse_hidden_languages, parse_queries, parse_stats_hidden, valid_login, valid_repository_name,
};
use crate::themes::find_theme;
use crate::types::{
    Background, CardKind, Color, ColorOverrides, CommandOptions, DEFAULT_DESCRIPTION_LINES,
    DEFAULT_LINE_HEIGHT, DEFAULT_THEME, DEFAULT_TIMEOUT_SECS, DEFAULT_TOKEN_ENV, Layout, Locale,
    Target,
};
use clap::error::ErrorKind as ClapErrorKind;
use clap::{ArgAction, Args, Parser, Subcommand};
use std::{ffi::OsString, io::Write, path::PathBuf, time::Duration};
pub const VERSION: &str = "0.1.0";
const EXIT_HELP: &str = "Exit codes: 0 success, 1 local IO/SVG error, 2 arguments, 3 not found, 4 rate limit, 5 network/API error.\nDefault: theme=default, locale=en, timeout=20, count=5; languages exclude-fork=true.\nExamples:\n  statforge stats octocat -o stats.svg\n  statforge languages octocat -o languages.svg --theme dracula\n  statforge repo octocat/Hello-World -o repo.svg\n  statforge gist octocat -o gist.svg --count 3\nExample:\n  statforge stats octocat -o stats.svg";
#[derive(Debug, Parser)]
#[command(name = "statforge", version = "0.1.0", about = "Generate GitHub profile stats cards locally as static SVG files.", disable_help_subcommand = true, after_help = EXIT_HELP)]
struct Cli {
    #[command(subcommand)]
    command: CliCommand,
}
#[derive(Debug, Subcommand)]
enum CliCommand {
    #[command(after_help = EXIT_HELP)]
    Stats(StatsArgs),
    #[command(after_help = EXIT_HELP)]
    Languages(LanguagesArgs),
    #[command(after_help = EXIT_HELP)]
    Repo(RepoArgs),
    #[command(after_help = EXIT_HELP)]
    Gist(GistArgs),
}
#[derive(Debug, Args)]
struct CommonArgs {
    #[arg(short = 'o', long, value_name = "SVG", help = "Output .svg path.")]
    output: PathBuf,
    #[arg(long, value_name = "NAME", value_parser = validate_token_env, help = "Token env name.")]
    token_env: Option<String>,
    #[arg(long, value_name = "NAME", help = "Built-in theme.")]
    theme: Option<String>,
    #[arg(long, value_name = "TEXT", help = "Custom title.")]
    title: Option<String>,
    #[arg(long, value_name = "TAG", value_parser = parse_locale, help = "Visible labels.")]
    locale: Option<Locale>,
    #[arg(long, value_name = "COLOR", value_parser = parse_background, help = "Background.")]
    bg: Option<Background>,
    #[arg(long, value_name = "COLOR", value_parser = parse_color, help = "Border color.")]
    border: Option<Color>,
    #[arg(long, value_name = "COLOR", value_parser = parse_color, help = "Title color.")]
    title_color: Option<Color>,
    #[arg(long, value_name = "COLOR", value_parser = parse_color, help = "Text color.")]
    text_color: Option<Color>,
    #[arg(long, value_name = "COLOR", value_parser = parse_color, help = "Icon color.")]
    icon_color: Option<Color>,
    #[arg(long, value_name = "QUERY", action = ArgAction::Append, help = "Legacy query.")]
    query: Vec<String>,
    #[arg(long, help = "Replace existing file.")]
    force: bool,
    #[arg(long, value_name = "SECONDS", value_parser = parse_timeout, help = "HTTP timeout.")]
    timeout: Option<Duration>,
}
#[derive(Debug, Args)]
struct StatsArgs {
    #[arg(value_name = "USER", value_parser = parse_user, help = "GitHub login.")]
    user: String,
    #[command(flatten)]
    common: CommonArgs,
    #[arg(long, value_name = "LIST", help = "Comma-separated hide keys.")]
    hide: Option<String>,
    #[arg(long, help = "Hide rank.")]
    hide_rank: bool,
    #[arg(long, value_name = "KIND", value_parser = parse_layout, help = "Rank layout.")]
    layout: Option<Layout>,
    #[arg(long, value_name = "N", value_parser = parse_count, help = "Ignored for stats.")]
    count: Option<u8>,
}
#[derive(Debug, Args)]
struct LanguagesArgs {
    #[arg(value_name = "USER", value_parser = parse_user, help = "GitHub login.")]
    user: String,
    #[command(flatten)]
    common: CommonArgs,
    #[arg(long, value_name = "LIST", help = "Comma-separated languages.")]
    hide: Option<String>,
    #[arg(long, value_name = "N", value_parser = parse_count, help = "Number of languages.")]
    count: Option<u8>,
    #[arg(long, conflicts_with = "no_exclude_fork", help = "Exclude forks.")]
    exclude_fork: bool,
    #[arg(long, conflicts_with = "exclude_fork", help = "Include forks.")]
    no_exclude_fork: bool,
}
#[derive(Debug, Args)]
struct RepoArgs {
    #[arg(value_name = "OWNER/REPO", help = "Repository in OWNER/REPO form.")]
    repository: String,
    #[command(flatten)]
    common: CommonArgs,
}
#[derive(Debug, Args)]
struct GistArgs {
    #[arg(value_name = "USER", value_parser = parse_user, help = "GitHub login.")]
    user: String,
    #[command(flatten)]
    common: CommonArgs,
    #[arg(long, value_name = "N", value_parser = parse_count, help = "Number of gists.")]
    count: Option<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    pub options: CommandOptions,
    pub warnings: Vec<Warning>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseOutcome {
    Command(Box<ParsedCommand>),
    Help(String),
    Version(String),
}
pub fn parse() -> Result<ParsedCommand> {
    match parse_from(std::env::args_os())? {
        ParseOutcome::Command(command) => Ok(*command),
        ParseOutcome::Help(text) | ParseOutcome::Version(text) => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(text.as_bytes())
                .and_then(|_| stdout.flush())
                .map_err(|error| Error::io(format!("cannot write output: {error}")))?;
            drop(stdout);
            std::process::exit(0);
        }
    }
}
pub fn parse_from<I, T>(args: I) -> Result<ParseOutcome>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let command = args
        .iter()
        .filter_map(|arg| arg.to_str())
        .find_map(|arg| match arg {
            "stats" => Some("stats"),
            "languages" => Some("languages"),
            "repo" => Some("repo"),
            "gist" => Some("gist"),
            _ => None,
        })
        .unwrap_or("stats");
    match Cli::try_parse_from(args) {
        Ok(cli) => build_command(cli).map(Box::new).map(ParseOutcome::Command),
        Err(error) => match error.kind() {
            ClapErrorKind::DisplayHelp => Ok(ParseOutcome::Help(error.to_string())),
            ClapErrorKind::DisplayVersion => Ok(ParseOutcome::Version(error.to_string())),
            _ => Err(clap_error_to_args(&error, command)),
        },
    }
}
fn build_command(cli: Cli) -> Result<ParsedCommand> {
    match cli.command {
        CliCommand::Stats(args) => build_stats(args),
        CliCommand::Languages(args) => build_languages(args),
        CliCommand::Repo(args) => build_repo(args),
        CliCommand::Gist(args) => build_gist(args),
    }
}
fn build_stats(args: StatsArgs) -> Result<ParsedCommand> {
    let (mut options, warnings) = resolve_common(
        CardKind::Stats,
        &args.user,
        Target::User(args.user.clone()),
        args.common,
    )?;
    let _ = args.count;
    if let Some(value) = args.hide {
        options.hidden_stats = parse_stats_hidden(&value)?;
    }
    options.hide_rank |= args.hide_rank;
    options.layout = args.layout.unwrap_or_default();
    Ok(ParsedCommand { options, warnings })
}
fn build_languages(args: LanguagesArgs) -> Result<ParsedCommand> {
    let (mut options, warnings) = resolve_common(
        CardKind::Languages,
        &args.user,
        Target::User(args.user.clone()),
        args.common,
    )?;
    options.count = args.count.or(options.count);
    if let Some(value) = args.hide {
        options.hidden_languages = parse_hidden_languages(&value)?;
    }
    options.exclude_fork = !args.no_exclude_fork || args.exclude_fork;
    Ok(ParsedCommand { options, warnings })
}
fn build_repo(args: RepoArgs) -> Result<ParsedCommand> {
    let (owner, repo) = parse_repository(&args.repository)?;
    let target = Target::Repository {
        owner: owner.clone(),
        repo,
    };
    let (options, warnings) = resolve_common(CardKind::Repo, &owner, target, args.common)?;
    Ok(ParsedCommand { options, warnings })
}
fn build_gist(args: GistArgs) -> Result<ParsedCommand> {
    let (mut options, warnings) = resolve_common(
        CardKind::Gist,
        &args.user,
        Target::User(args.user.clone()),
        args.common,
    )?;
    options.count = args.count;
    Ok(ParsedCommand { options, warnings })
}
fn resolve_common(
    kind: CardKind,
    expected_login: &str,
    target: Target,
    common: CommonArgs,
) -> Result<(CommandOptions, Vec<Warning>)> {
    let cli_theme = common
        .theme
        .as_deref()
        .map(|value| validate_cli_theme(value, kind))
        .transpose()?;
    let parsed = parse_queries(
        kind,
        expected_login,
        common.query.iter().map(String::as_str),
    )?;
    validate_output(&common.output, common.force)?;
    let lines = parsed.values.description_lines_count;
    let options = CommandOptions {
        kind,
        target,
        output: common.output,
        token_env: common
            .token_env
            .unwrap_or_else(|| DEFAULT_TOKEN_ENV.to_owned()),
        theme: cli_theme
            .or(parsed.values.theme)
            .unwrap_or_else(|| DEFAULT_THEME.to_owned()),
        title: common
            .title
            .as_deref()
            .map(validate_title)
            .transpose()?
            .or(parsed.values.title),
        hide_title: parsed.values.hide_title.unwrap_or(false),
        locale: common.locale.or(parsed.values.locale).unwrap_or_default(),
        layout: Layout::default(),
        hide_rank: parsed.values.hide_rank.unwrap_or(false),
        rank_icon: parsed.values.rank_icon.unwrap_or_default(),
        count: parsed.values.langs_count,
        exclude_fork: kind == CardKind::Languages,
        hide_progress: parsed.values.hide_progress.unwrap_or(false),
        show_owner: parsed.values.show_owner.unwrap_or(false),
        show_icons: parsed.values.show_icons.unwrap_or(false),
        line_height: parsed.values.line_height.unwrap_or(DEFAULT_LINE_HEIGHT),
        description_lines_count: lines.unwrap_or(DEFAULT_DESCRIPTION_LINES),
        exclude_repos: parsed.values.exclude_repos.unwrap_or_default(),
        hidden_stats: parsed.values.hidden_stats.unwrap_or_default(),
        hidden_languages: parsed.values.hidden_languages.unwrap_or_default(),
        colors: ColorOverrides {
            background: common.bg.or(parsed.values.colors.background),
            border: common.border.or(parsed.values.colors.border),
            title: common.title_color.or(parsed.values.colors.title),
            text: common.text_color.or(parsed.values.colors.text),
            icon: common.icon_color.or(parsed.values.colors.icon),
        },
        force: common.force,
        timeout: common
            .timeout
            .unwrap_or_else(|| Duration::from_secs(DEFAULT_TIMEOUT_SECS)),
    };
    Ok((options, parsed.warnings))
}
fn clap_error_to_args(error: &clap::Error, command: &str) -> Error {
    let text = error.to_string();
    let message = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("error: "))
        .unwrap_or("invalid command line arguments");
    Error::args_message(format!(
        "{message}; run `statforge {command} --help` for usage."
    ))
}
fn validate_cli_theme(value: &str, kind: CardKind) -> Result<String> {
    if let Some(theme) = find_theme(value) {
        return Ok(theme.name.to_owned());
    }
    let command = match kind {
        CardKind::Stats => "stats",
        CardKind::Languages => "languages",
        CardKind::Repo => "repo",
        CardKind::Gist => "gist",
    };
    Err(Error::invalid_theme(value, Some(command)))
}
fn parse_repository(value: &str) -> Result<(String, String)> {
    let mut pieces = value.split('/');
    let (Some(owner), Some(repo), None) = (pieces.next(), pieces.next(), pieces.next()) else {
        return Err(Error::args("OWNER/REPO must contain exactly one `/`"));
    };
    if !valid_login(owner) || !valid_repository_name(repo) {
        let message = "OWNER/REPO must contain a valid GitHub owner and repository name";
        return Err(Error::args(message));
    }
    Ok((owner.to_owned(), repo.to_owned()))
}
fn parse_user(value: &str) -> Result<String> {
    valid_login(value)
        .then(|| value.to_owned())
        .ok_or_else(|| Error::args("USER must be a valid GitHub login"))
}
fn validate_token_env(value: &str) -> Result<String> {
    if crate::api::valid_env_name(value) {
        Ok(value.to_owned())
    } else {
        Err(Error::args(
            "`--token-env` must match `[A-Z][A-Z0-9_]{0,63}`",
        ))
    }
}
fn validate_title(value: &str) -> Result<String> {
    if value.chars().count() > 120 {
        let message = "`--title` must contain at most 120 Unicode scalar values";
        return Err(Error::args(message));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::args("`--title` must not contain control characters"));
    }
    Ok(value.to_owned())
}
fn parse_locale(value: &str) -> Result<Locale> {
    Locale::parse(value).ok_or_else(|| Error::args("`--locale` must be `en`, `zh-CN`, or `ja`"))
}
fn parse_layout(value: &str) -> Result<Layout> {
    Layout::parse(value).ok_or_else(|| Error::args("`--layout` must be `default` or `compact`"))
}
fn parse_color(value: &str) -> Result<Color> {
    Color::parse(value).ok_or_else(|| Error::args("color must use `#RRGGBB` format"))
}
fn parse_background(value: &str) -> Result<Background> {
    Background::parse(value)
        .ok_or_else(|| Error::args("background must be `transparent` or use `#RRGGBB`"))
}
fn parse_count(value: &str) -> Result<u8> {
    parse_range(value, 1, 10).map(|number| number as u8)
}
fn parse_timeout(value: &str) -> Result<Duration> {
    parse_range(value, 1, 120).map(|duration| Duration::from_secs(u64::from(duration)))
}
fn parse_range(value: &str, min: u32, max: u32) -> Result<u32> {
    let fail = || {
        Error::args(format!(
            "value must be an ASCII decimal integer between {min} and {max}"
        ))
    };
    let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    value
        .parse::<u32>()
        .ok()
        .filter(|number| digits && (min..=max).contains(number))
        .ok_or_else(fail)
}
