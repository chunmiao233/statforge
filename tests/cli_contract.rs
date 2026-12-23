//! Offline process-level CLI contract tests for the statforge binary.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_statforge")
}

fn base_command() -> Command {
    let mut command = Command::new(bin());
    command.env_remove("GITHUB_TOKEN");
    command
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = base_command();
    command.args(args);
    command
        .output()
        .expect("failed to execute statforge process")
}

fn stdout_string(output: &Output) -> String {
    // clap prints the binary file name in usage lines, which carries an
    // ".exe" suffix on Windows; normalize it so the contract strings match
    // on every platform.
    String::from_utf8_lossy(&output.stdout).replace("statforge.exe", "statforge")
}

fn stderr_string(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_ok(output: &Output, context: &str) {
    let stderr = stderr_string(output);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{context}: expected exit code 0; stderr: {stderr}"
    );
    assert!(
        output.stderr.is_empty(),
        "{context}: unexpected stderr: {stderr}"
    );
}

fn assert_args_error(output: &Output, context: &str) {
    let stderr = stderr_string(output);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{context}: expected exit code 2; stderr: {stderr}"
    );
    assert!(
        output.stdout.is_empty(),
        "{context}: expected empty stdout, got: {}",
        stdout_string(output)
    );
    let first_line = stderr.lines().next().unwrap_or("");
    assert!(
        first_line.starts_with("ERROR ARGS "),
        "{context}: expected `ERROR ARGS ` prefix, got {first_line:?}; stderr: {stderr}"
    );
    assert!(
        first_line.len() > "ERROR ARGS ".len(),
        "{context}: missing remedy text after `ERROR ARGS `: {stderr}"
    );
    assert!(
        !stderr.contains("panicked at"),
        "{context}: panic detail leaked to stderr: {stderr}"
    );
}

fn command_args(command: &str, target: &str, output: &Path, extras: &[&str]) -> Vec<OsString> {
    let mut args = vec![
        OsString::from(command),
        OsString::from(target),
        OsString::from("-o"),
        output.as_os_str().to_os_string(),
    ];
    args.extend(extras.iter().map(|value| OsString::from(*value)));
    args
}

fn assert_command_args_error(
    command: &str,
    target: &str,
    output: &Path,
    extras: &[&str],
    context: &str,
) {
    let process = run(command_args(command, target, output, extras));
    assert_args_error(&process, context);
}

#[test]
fn root_help_and_version_contract() {
    for flag in ["--help", "-h"] {
        let output = run([flag]);
        assert_ok(&output, flag);
        let stdout = stdout_string(&output);
        for needle in [
            "Generate GitHub profile stats cards",
            "Usage: statforge",
            "stats",
            "languages",
            "repo",
            "gist",
            "Exit codes:",
            "Examples:",
            "--help",
            "--version",
        ] {
            assert!(
                stdout.contains(needle),
                "root help {flag} missing {needle:?}:\n{stdout}"
            );
        }
    }

    for flag in ["--version", "-V"] {
        let output = run([flag]);
        assert_ok(&output, flag);
        assert_eq!(
            stdout_string(&output),
            "statforge 0.1.0\n",
            "version output for {flag}"
        );
    }
}

#[test]
fn all_command_help_contract() {
    struct HelpCase {
        command: &'static str,
        target: &'static str,
        specific: &'static [&'static str],
    }

    let cases = [
        HelpCase {
            command: "stats",
            target: "<USER>",
            specific: &["--hide", "--hide-rank", "--layout <KIND>", "--count <N>"],
        },
        HelpCase {
            command: "languages",
            target: "<USER>",
            specific: &[
                "--hide",
                "--count <N>",
                "--exclude-fork",
                "--no-exclude-fork",
            ],
        },
        HelpCase {
            command: "repo",
            target: "<OWNER/REPO>",
            specific: &[],
        },
        HelpCase {
            command: "gist",
            target: "<USER>",
            specific: &["--count <N>"],
        },
    ];
    let common = [
        "--output <SVG>",
        "--token-env <NAME>",
        "--theme <NAME>",
        "--title <TEXT>",
        "--locale <TAG>",
        "--bg <COLOR>",
        "--border <COLOR>",
        "--title-color <COLOR>",
        "--text-color <COLOR>",
        "--icon-color <COLOR>",
        "--query <QUERY>",
        "--force",
        "--timeout <SECONDS>",
    ];

    for case in cases {
        let command = case.command;
        for flag in ["--help", "-h"] {
            let output = run([command, flag]);
            let context = format!("{command} {flag}");
            assert_ok(&output, &context);
            let stdout = stdout_string(&output);
            let usage = format!("Usage: statforge {command}");
            assert!(
                stdout.contains(&usage),
                "{context}: missing usage {usage:?}:\n{stdout}"
            );
            assert!(
                stdout.contains(case.target),
                "{context}: missing target {:?}:\n{stdout}",
                case.target
            );
            for &needle in &common {
                assert!(
                    stdout.contains(needle),
                    "{context}: missing common option {needle:?}:\n{stdout}"
                );
            }
            for &needle in case.specific {
                assert!(
                    stdout.contains(needle),
                    "{context}: missing specific option {needle:?}:\n{stdout}"
                );
            }
            for needle in ["Default:", "Exit codes:", "Example:"] {
                assert!(
                    stdout.contains(needle),
                    "{context}: missing {needle:?}:\n{stdout}"
                );
            }
        }
    }
}

#[test]
fn argument_shape_errors_exit_2() {
    let cases: &[&[&str]] = &[
        &[],
        &["unknown"],
        &["help"],
        &["--unknown"],
        &["--ver"],
        &["stats"],
        &["stats", "octocat"],
        &["stats", "octocat", "-o"],
        &["stats", "octocat", "-o", "out.svg", "--unknown"],
        &["stats", "--version"],
        &["stats", "https://github.com/octocat", "-o", "out.svg"],
        &["stats", "bad--name", "-o", "out.svg"],
        &["stats", "octocat-", "-o", "out.svg"],
        &["repo", "octocat", "-o", "out.svg"],
        &["repo", "octocat/Hello-World/extra", "-o", "out.svg"],
        &["repo", "octocat/bad name", "-o", "out.svg"],
        &[
            "languages",
            "octocat",
            "-o",
            "out.svg",
            "--exclude-fork",
            "--no-exclude-fork",
        ],
        &["stats", "octocat", "-o", "out.svg", "--no-exclude-fork"],
        &[
            "languages",
            "octocat",
            "-o",
            "out.svg",
            "--layout",
            "compact",
        ],
        &[
            "repo",
            "octocat/Hello-World",
            "-o",
            "out.svg",
            "--hide-rank",
        ],
        &["gist", "octocat", "-o", "out.svg", "--hide", "stars"],
    ];

    for &args in cases {
        let output = run(args.iter().copied());
        let context = format!("args {args:?}");
        assert_args_error(&output, &context);
    }
}

#[test]
fn option_validation_errors_exit_2() {
    let dir = tempdir().expect("create temporary directory");
    let svg = dir.path().join("card.svg");
    let bad_ext = dir.path().join("card.txt");

    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--theme", "missing-theme"],
        "invalid theme",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--token-env", "lowercase"],
        "invalid --token-env",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--locale", "fr"],
        "invalid locale",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--layout", "wide"],
        "invalid layout",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--border", "red"],
        "invalid border color",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--bg", "#12345"],
        "invalid background color",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--title-color", "#GGGGGG"],
        "invalid title color",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--icon-color", "112233"],
        "invalid icon color",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--timeout", "0"],
        "timeout lower bound",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--timeout", "121"],
        "timeout upper bound",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--timeout", "1.5"],
        "timeout non-integer",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--title", "bad\nvalue"],
        "control character in title",
    );
    let long_title = "x".repeat(121);
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--title", long_title.as_str()],
        "overlong title",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--hide", "bogus"],
        "unknown stats hide key",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--hide", "stars,stars"],
        "duplicate stats hide key",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--hide", "stars,,forks"],
        "empty stats hide key",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &svg,
        &["--count", "0"],
        "stats count lower bound",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &svg,
        &["--count", "11"],
        "languages count upper bound",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &svg,
        &["--hide", "Rust,Rust"],
        "duplicate hidden language",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &svg,
        &["--hide", "Rust,,Go"],
        "empty hidden language",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &svg,
        &["--hide", "bad\nlang"],
        "control hidden language",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &svg,
        &["--exclude-fork", "--no-exclude-fork"],
        "conflicting fork options",
    );
    assert_command_args_error(
        "gist",
        "octocat",
        &svg,
        &["--count", "0"],
        "gist count lower bound",
    );

    let duplicate_theme = run(command_args(
        "stats",
        "octocat",
        &bad_ext,
        &["--theme", "default", "--theme", "nord"],
    ));
    assert_args_error(&duplicate_theme, "duplicate --theme");
    let duplicate_theme_stderr = stderr_string(&duplicate_theme);
    assert!(
        duplicate_theme_stderr.contains("--theme"),
        "duplicate --theme error did not mention the option: {duplicate_theme_stderr}"
    );

    let duplicate_force = run(command_args(
        "stats",
        "octocat",
        &bad_ext,
        &["--force", "--force"],
    ));
    assert_args_error(&duplicate_force, "duplicate --force");
    let duplicate_force_stderr = stderr_string(&duplicate_force);
    assert!(
        duplicate_force_stderr.contains("--force"),
        "duplicate --force error did not mention the option: {duplicate_force_stderr}"
    );
}

#[test]
fn legacy_query_errors_exit_2() {
    let dir = tempdir().expect("create temporary directory");
    let bad_ext = dir.path().join("query.txt");

    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "foo=bar"],
        "unknown query key",
    );

    let unsupported = [
        "card_width=450",
        "card_height=100",
        "border_radius=4",
        "cache_seconds=60",
        "api_domain=https%3A%2F%2Fexample.com",
        "exclude=repo",
        "custom_image=payload",
    ];
    for &query in &unsupported {
        let context = format!("unsupported query {query:?}");
        assert_command_args_error("stats", "octocat", &bad_ext, &["--query", query], &context);
    }

    for &query in &["custom_title=%ZZ", "custom_title=%2", "custom_title=%"] {
        let context = format!("invalid percent encoding {query:?}");
        assert_command_args_error("stats", "octocat", &bad_ext, &["--query", query], &context);
    }

    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "theme=default&theme=nord"],
        "duplicate query key",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "username=someone-else"],
        "username mismatch",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "show_icons=True"],
        "uppercase boolean",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "hide_title=1"],
        "non-boolean query value",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "rank_icon=octocat"],
        "invalid rank icon",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "line_height=19"],
        "line height lower bound",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "line_height=41"],
        "line height upper bound",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "line_height=abc"],
        "line height non-integer",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "langs_count=0"],
        "langs count lower bound",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "langs_count=11"],
        "langs count upper bound",
    );
    assert_command_args_error(
        "repo",
        "octocat/Hello-World",
        &bad_ext,
        &["--query", "description_lines_count=0"],
        "description lines lower bound",
    );
    assert_command_args_error(
        "repo",
        "octocat/Hello-World",
        &bad_ext,
        &["--query", "description_lines_count=6"],
        "description lines upper bound",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "count_private=true"],
        "count_private=true rejected",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "size_weight=1"],
        "size_weight rejected",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "theme=not-a-theme"],
        "invalid query theme",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "locale=fr"],
        "invalid query locale",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "bg_color=red"],
        "invalid query background",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "title_color=red"],
        "invalid query title color",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "border_color=red"],
        "invalid query border color",
    );

    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "show_owner=true"],
        "show_owner on stats",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "langs_count=3"],
        "langs_count on stats",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "hide_progress=true"],
        "hide_progress on stats",
    );
    assert_command_args_error(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "description_lines_count=2"],
        "description_lines_count on stats",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "hide_rank=true"],
        "hide_rank on languages",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "show_owner=true"],
        "show_owner on languages",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "icon_color=%23ffffff"],
        "icon_color on languages",
    );
    assert_command_args_error(
        "languages",
        "octocat",
        &bad_ext,
        &["--query", "rank_icon=github"],
        "rank_icon on languages",
    );
    assert_command_args_error(
        "repo",
        "octocat/Hello-World",
        &bad_ext,
        &["--query", "hide=stars"],
        "hide on repo",
    );
    assert_command_args_error(
        "repo",
        "octocat/Hello-World",
        &bad_ext,
        &["--query", "exclude_repo=foo"],
        "exclude_repo on repo",
    );
    assert_command_args_error(
        "gist",
        "octocat",
        &bad_ext,
        &["--query", "show_icons=true"],
        "show_icons on gist",
    );
    assert_command_args_error(
        "gist",
        "octocat",
        &bad_ext,
        &["--query", "line_height=25"],
        "line_height on gist",
    );

    let duplicate_query = run(command_args(
        "stats",
        "octocat",
        &bad_ext,
        &["--query", "theme=default", "--query", "theme=nord"],
    ));
    assert_args_error(&duplicate_query, "duplicate query key across occurrences");
    let duplicate_query_stderr = stderr_string(&duplicate_query);
    assert!(
        !duplicate_query_stderr.contains(".svg"),
        "duplicate query key was masked by output validation: {duplicate_query_stderr}"
    );
}

#[test]
fn output_path_errors_exit_2() {
    let dir = tempdir().expect("create temporary directory");

    let dash = run(["stats", "octocat", "--output=-"]);
    assert_args_error(&dash, "dash output path");

    let bad_ext = dir.path().join("card.txt");
    let output = run(command_args("stats", "octocat", &bad_ext, &[]));
    assert_args_error(&output, "non-svg output extension");
    let output_stderr = stderr_string(&output);
    assert!(
        output_stderr.contains(".svg"),
        "non-svg output error did not mention .svg: {output_stderr}"
    );

    let existing = dir.path().join("existing.svg");
    fs::write(&existing, b"old").expect("write existing output file");
    let output = run(command_args("stats", "octocat", &existing, &[]));
    assert_args_error(&output, "existing output without --force");
    let existing_stderr = stderr_string(&output);
    assert!(
        existing_stderr.contains("--force"),
        "existing-file error did not mention --force: {existing_stderr}"
    );

    let folder = dir.path().join("folder.svg");
    fs::create_dir(&folder).expect("create directory output path");
    let output = run(command_args("stats", "octocat", &folder, &["--force"]));
    assert_args_error(&output, "directory output path");
    let folder_stderr = stderr_string(&output);
    assert!(
        folder_stderr.contains("directory"),
        "directory output error did not mention directory: {folder_stderr}"
    );

    #[cfg(unix)]
    {
        let target = dir.path().join("target.txt");
        fs::write(&target, b"target").expect("write symlink target");
        let link = dir.path().join("link.svg");
        std::os::unix::fs::symlink(&target, &link).expect("create output symlink");
        let output = run(command_args("stats", "octocat", &link, &["--force"]));
        assert_args_error(&output, "symlink output path");
        let link_stderr = stderr_string(&output);
        assert!(
            link_stderr.contains("symbolic link"),
            "symlink output error did not mention symbolic link: {link_stderr}"
        );
    }
}

#[test]
fn double_dash_terminates_option_parsing() {
    for args in [["--", "--version"], ["--", "--help"]] {
        let output = run(args);
        let context = format!("root terminator case {args:?}");
        assert_args_error(&output, &context);
    }

    let dir = tempdir().expect("create temporary directory");
    let bad_ext = dir.path().join("card.txt");
    let output = base_command()
        .arg("stats")
        .arg("-o")
        .arg(bad_ext.as_os_str())
        .arg("--")
        .arg("octocat")
        .output()
        .expect("failed to execute statforge process");
    assert_args_error(&output, "double dash before positional user");
    let stderr = stderr_string(&output);
    assert!(
        stderr.contains(".svg"),
        "expected output validation after `--`; stderr: {stderr}"
    );

    let svg = dir.path().join("card.svg");
    let output = base_command()
        .arg("stats")
        .arg("-o")
        .arg(svg.as_os_str())
        .arg("--")
        .arg("--help")
        .output()
        .expect("failed to execute statforge process");
    assert_args_error(&output, "option-like positional after double dash");
}
