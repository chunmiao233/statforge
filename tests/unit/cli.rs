use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use tempfile::{TempDir, tempdir};

use crate::cli::{ParseOutcome, ParsedCommand, VERSION, parse_from};
use crate::error::Result;
use crate::types::{Background, CardKind, Color, Layout, Locale, RankIcon};

fn parse_args(args: &[&str]) -> Result<ParseOutcome> {
    let mut argv = vec![OsString::from("statforge")];
    argv.extend(args.iter().copied().map(OsString::from));
    parse_from(argv)
}

fn command(args: &[&str]) -> ParsedCommand {
    match parse_args(args) {
        Ok(ParseOutcome::Command(command)) => *command,
        Ok(ParseOutcome::Help(text)) => panic!("expected command, got help: {text}"),
        Ok(ParseOutcome::Version(text)) => {
            panic!("expected command, got version: {text}")
        }
        Err(error) => panic!("expected command, got error: {error}"),
    }
}

fn error_text(args: &[&str]) -> String {
    match parse_args(args) {
        Err(error) => error.render_with_secret(None),
        Ok(outcome) => panic!("expected an error for {args:?}, got {outcome:?}"),
    }
}

fn assert_error(args: &[&str]) {
    let text = error_text(args);
    assert!(!text.is_empty(), "empty error message for {args:?}");
}

fn help_text(args: &[&str]) -> String {
    match parse_args(args) {
        Ok(ParseOutcome::Help(text)) => text,
        Ok(ParseOutcome::Version(text)) => panic!("expected help, got version: {text}"),
        Ok(ParseOutcome::Command(command)) => {
            panic!("expected help, got command: {command:?}")
        }
        Err(error) => panic!("expected help, got error: {error}"),
    }
}

fn version_text(args: &[&str]) -> String {
    match parse_args(args) {
        Ok(ParseOutcome::Version(text)) => text,
        Ok(ParseOutcome::Help(text)) => panic!("expected version, got help: {text}"),
        Ok(ParseOutcome::Command(command)) => {
            panic!("expected version, got command: {command:?}")
        }
        Err(error) => panic!("expected version, got error: {error}"),
    }
}

fn svg_path(dir: &TempDir, name: &str) -> String {
    dir.path().join(name).to_string_lossy().into_owned()
}

fn assert_help_contract(text: &str, required: &[&str]) {
    assert!(text.contains("Usage:"));
    assert!(text.contains("Exit codes:"));
    assert!(text.contains("Example"));
    for item in required {
        assert!(text.contains(item), "help output missing `{item}`");
    }
}

#[test]
fn version_and_help_cover_all_entry_points() {
    assert_eq!(VERSION, "0.1.0");
    let expected_version = format!("statforge {VERSION}");
    assert_eq!(
        version_text(&["--version"]).trim(),
        expected_version.as_str()
    );
    assert_eq!(version_text(&["-V"]).trim(), expected_version.as_str());
    assert!(help_text(&["-h"]).contains("Usage:"));

    let root_help = help_text(&["--help"]);
    assert_help_contract(&root_help, &["stats", "languages", "repo", "gist"]);

    let stats_help = help_text(&["stats", "--help"]);
    assert_help_contract(
        &stats_help,
        &[
            "--output",
            "--token-env",
            "--theme",
            "--title",
            "--locale",
            "--bg",
            "--border",
            "--title-color",
            "--text-color",
            "--icon-color",
            "--query",
            "--force",
            "--timeout",
            "--hide",
            "--hide-rank",
            "--layout",
            "--count",
        ],
    );

    let languages_help = help_text(&["languages", "--help"]);
    assert_help_contract(
        &languages_help,
        &["--exclude-fork", "--no-exclude-fork", "--hide", "--count"],
    );

    let repo_help = help_text(&["repo", "--help"]);
    assert_help_contract(&repo_help, &["OWNER/REPO"]);

    let gist_help = help_text(&["gist", "--help"]);
    assert_help_contract(&gist_help, &["--count"]);
}

#[test]
fn defaults_follow_card_contract() {
    let dir = tempdir().unwrap();
    let stats_out = svg_path(&dir, "stats.svg");
    let stats = command(&["stats", "octocat", "-o", stats_out.as_str()]);
    let options = &stats.options;

    assert_eq!(options.kind, CardKind::Stats);
    assert_eq!(options.output, PathBuf::from(stats_out.as_str()));
    assert_eq!(options.token_env, "GITHUB_TOKEN");
    assert_eq!(options.theme, "default");
    assert!(options.title.is_none());
    assert!(!options.hide_title);
    assert_eq!(options.locale, Locale::parse("en").unwrap());
    assert_eq!(options.layout, Layout::parse("default").unwrap());
    assert!(!options.hide_rank);
    assert_eq!(options.rank_icon, RankIcon::parse("default").unwrap());
    assert!(options.count.is_none());
    assert!(!options.hide_progress);
    assert!(!options.show_owner);
    assert!(!options.show_icons);
    assert_eq!(options.line_height, 25);
    assert_eq!(options.description_lines_count, 2);
    assert!(options.exclude_repos.is_empty());
    assert!(!options.hidden_stats.repositories);
    assert!(!options.hidden_stats.followers);
    assert!(!options.hidden_stats.following);
    assert!(!options.hidden_stats.stars);
    assert!(!options.hidden_stats.forks);
    assert!(!options.hidden_stats.contributions);
    assert!(options.hidden_languages.is_empty());
    assert!(options.colors.background.is_none());
    assert!(options.colors.border.is_none());
    assert!(options.colors.title.is_none());
    assert!(options.colors.text.is_none());
    assert!(options.colors.icon.is_none());
    assert!(!options.force);
    assert_eq!(options.timeout, Duration::from_secs(20));
    assert!(stats.warnings.is_empty());

    let languages_out = svg_path(&dir, "languages.svg");
    let languages = command(&["languages", "octocat", "-o", languages_out.as_str()]);
    assert_eq!(languages.options.kind, CardKind::Languages);
    assert!(languages.options.exclude_fork);
    assert!(languages.options.count.is_none());
    assert!(languages.options.hidden_languages.is_empty());

    let repo_out = svg_path(&dir, "repo.svg");
    let repo = command(&["repo", "octocat/Hello-World", "-o", repo_out.as_str()]);
    assert_eq!(repo.options.kind, CardKind::Repo);

    let gist_out = svg_path(&dir, "gist.svg");
    let gist = command(&["gist", "octocat", "-o", gist_out.as_str()]);
    assert_eq!(gist.options.kind, CardKind::Gist);
    assert!(gist.options.count.is_none());
}

#[test]
fn cli_and_query_produce_equivalent_options() {
    let dir = tempdir().unwrap();

    let stats_out = svg_path(&dir, "stats.svg");
    let stats_cli = [
        "stats",
        "octocat",
        "-o",
        stats_out.as_str(),
        "--theme",
        "dracula",
        "--title",
        "Stats & More",
        "--locale",
        "zh-CN",
        "--bg",
        "#102030",
        "--border",
        "#405060",
        "--title-color",
        "#708090",
        "--text-color",
        "#a0b0c0",
        "--icon-color",
        "#d0e0f0",
        "--hide",
        "repositories,stars",
        "--hide-rank",
    ];
    let stats_query = "username=octocat&theme=dracula&custom_title=Stats+%26+More&\
locale=zh-CN&bg_color=%23102030&border_color=%23405060&\
title_color=%23708090&text_color=%23a0b0c0&icon_color=%23d0e0f0&\
hide=repositories,stars&hide_rank=true";
    let stats_query_args = [
        "stats",
        "octocat",
        "-o",
        stats_out.as_str(),
        "--query",
        stats_query,
    ];
    assert_eq!(command(&stats_cli), command(&stats_query_args));

    let languages_out = svg_path(&dir, "languages.svg");
    let languages_cli = [
        "languages",
        "octocat",
        "-o",
        languages_out.as_str(),
        "--theme",
        "nord",
        "--title",
        "Languages",
        "--locale",
        "ja",
        "--bg",
        "transparent",
        "--border",
        "#102030",
        "--title-color",
        "#405060",
        "--text-color",
        "#708090",
        "--hide",
        "Rust,Python",
        "--count",
        "7",
    ];
    let languages_query = "username=octocat&theme=nord&custom_title=Languages&\
locale=ja&bg_color=transparent&border_color=%23102030&\
title_color=%23405060&text_color=%23708090&hide=Rust,Python&langs_count=7";
    let languages_query_args = [
        "languages",
        "octocat",
        "-o",
        languages_out.as_str(),
        "--query",
        languages_query,
    ];
    assert_eq!(command(&languages_cli), command(&languages_query_args));

    let repo_out = svg_path(&dir, "repo.svg");
    let repo_cli = [
        "repo",
        "octocat/Hello-World",
        "-o",
        repo_out.as_str(),
        "--theme",
        "dracula",
        "--title",
        "Repo Card",
        "--locale",
        "en",
        "--bg",
        "#000000",
        "--border",
        "#111111",
        "--title-color",
        "#222222",
        "--text-color",
        "#333333",
        "--icon-color",
        "#444444",
    ];
    let repo_query = "username=octocat&theme=dracula&custom_title=Repo+Card&locale=en&\
bg_color=%23000000&border_color=%23111111&title_color=%23222222&\
text_color=%23333333&icon_color=%23444444";
    let repo_query_args = [
        "repo",
        "octocat/Hello-World",
        "-o",
        repo_out.as_str(),
        "--query",
        repo_query,
    ];
    assert_eq!(command(&repo_cli), command(&repo_query_args));

    let gist_out = svg_path(&dir, "gist.svg");
    let gist_cli = [
        "gist",
        "octocat",
        "-o",
        gist_out.as_str(),
        "--theme",
        "nord",
        "--title",
        "Gists",
        "--locale",
        "zh-CN",
        "--bg",
        "transparent",
        "--border",
        "#101010",
        "--title-color",
        "#202020",
        "--text-color",
        "#303030",
    ];
    let gist_query = "username=octocat&theme=nord&custom_title=Gists&locale=zh-CN&\
bg_color=transparent&border_color=%23101010&title_color=%23202020&\
text_color=%23303030";
    let gist_query_args = [
        "gist",
        "octocat",
        "-o",
        gist_out.as_str(),
        "--query",
        gist_query,
    ];
    assert_eq!(command(&gist_cli), command(&gist_query_args));
}

#[test]
fn explicit_cli_options_override_query_values() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "stats.svg");
    let query = "username=octocat&theme=nord&custom_title=Query&locale=ja&\
bg_color=%23111111&border_color=%23222222&title_color=%23333333&\
text_color=%23444444&icon_color=%23555555&hide=stars&hide_rank=false";
    let args = [
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        query,
        "--theme",
        "DRACULA",
        "--title",
        "CLI",
        "--locale",
        "zh-CN",
        "--bg",
        "#aaaaaa",
        "--title-color",
        "#bbbbbb",
        "--text-color",
        "#cccccc",
        "--icon-color",
        "#dddddd",
        "--hide",
        "followers",
        "--hide-rank",
    ];
    let parsed = command(&args);
    let options = &parsed.options;

    assert_eq!(options.theme, "dracula");
    assert_eq!(options.title.as_deref(), Some("CLI"));
    assert_eq!(options.locale, Locale::parse("zh-CN").unwrap());
    assert_eq!(
        options.colors.background,
        Some(Background::parse("#aaaaaa").unwrap())
    );
    assert_eq!(
        options.colors.border,
        Some(Color::parse("#222222").unwrap())
    );
    assert_eq!(options.colors.title, Some(Color::parse("#bbbbbb").unwrap()));
    assert_eq!(options.colors.text, Some(Color::parse("#cccccc").unwrap()));
    assert_eq!(options.colors.icon, Some(Color::parse("#dddddd").unwrap()));
    assert!(options.hidden_stats.followers);
    assert!(!options.hidden_stats.stars);
    assert!(options.hide_rank);

    let language_out = svg_path(&dir, "languages.svg");
    let language_query = "username=octocat&hide=Rust,Python&langs_count=3&hide_progress=true";
    let language_args = [
        "languages",
        "octocat",
        "-o",
        language_out.as_str(),
        "--query",
        language_query,
        "--hide",
        "Go",
        "--count",
        "8",
    ];
    let language = command(&language_args);
    assert_eq!(language.options.hidden_languages, vec!["Go".to_owned()]);
    assert_eq!(language.options.count, Some(8));
    assert!(language.options.hide_progress);

    let no_fork_out = svg_path(&dir, "no-fork.svg");
    let no_fork = command(&[
        "languages",
        "octocat",
        "-o",
        no_fork_out.as_str(),
        "--no-exclude-fork",
    ]);
    assert!(!no_fork.options.exclude_fork);

    let with_fork_out = svg_path(&dir, "with-fork.svg");
    let with_fork = command(&[
        "languages",
        "octocat",
        "-o",
        with_fork_out.as_str(),
        "--exclude-fork",
    ]);
    assert!(with_fork.options.exclude_fork);
}

#[test]
fn query_card_specific_values_map_to_options() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let stats_query = "username=octocat&show_icons=true&hide_title=true&hide_rank=true&\
rank_icon=percentile&line_height=40&icon_color=%23123456&\
exclude_repo=octocat%2Fold,plain&hide=forks&count_private=false";
    let stats = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        stats_query,
    ]);
    assert!(stats.options.show_icons);
    assert!(stats.options.hide_title);
    assert!(stats.options.hide_rank);
    assert_eq!(
        stats.options.rank_icon,
        RankIcon::parse("percentile").unwrap()
    );
    assert_eq!(stats.options.line_height, 40);
    assert_eq!(
        stats.options.colors.icon,
        Some(Color::parse("#123456").unwrap())
    );
    assert_eq!(
        stats.options.exclude_repos,
        vec!["octocat/old".to_owned(), "plain".to_owned()]
    );
    assert!(stats.options.hidden_stats.forks);
    assert!(stats.warnings.is_empty());

    let include_all = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "include_all_commits=true",
    ]);
    assert_eq!(include_all.warnings.len(), 1);

    let show = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "show=reviews,prs_merged",
    ]);
    assert_eq!(show.warnings.len(), 1);

    let languages_query = "username=octocat&hide_progress=true&line_height=20&\
langs_count=6&hide=Rust&exclude_repo=octocat%2Fold";
    let languages = command(&[
        "languages",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        languages_query,
    ]);
    assert!(languages.options.hide_progress);
    assert_eq!(languages.options.line_height, 20);
    assert_eq!(languages.options.count, Some(6));
    assert_eq!(languages.options.hidden_languages, vec!["Rust".to_owned()]);
    assert_eq!(
        languages.options.exclude_repos,
        vec!["octocat/old".to_owned()]
    );

    let repo_query = "username=octocat&show_owner=true&show_icons=true&\
description_lines_count=5&hide_title=true";
    let repo = command(&[
        "repo",
        "octocat/Hello-World",
        "-o",
        out.as_str(),
        "--query",
        repo_query,
    ]);
    assert!(repo.options.show_owner);
    assert!(repo.options.show_icons);
    assert!(repo.options.hide_title);
    assert_eq!(repo.options.description_lines_count, 5);

    let gist = command(&[
        "gist",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "username=octocat&description_lines_count=1&hide_title=true",
    ]);
    assert_eq!(gist.options.description_lines_count, 1);
    assert!(gist.options.hide_title);
}

#[test]
fn repeated_switches_and_duplicate_options_are_rejected() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let cases: Vec<Vec<&str>> = vec![
        vec!["stats", "octocat", "-o", out.as_str(), "-o", out.as_str()],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--theme",
            "nord",
            "--theme",
            "dracula",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--token-env",
            "GITHUB_TOKEN",
            "--token-env",
            "OTHER_TOKEN",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--timeout",
            "10",
            "--timeout",
            "20",
        ],
        vec!["stats", "octocat", "-o", out.as_str(), "--force", "--force"],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--hide",
            "stars",
            "--hide",
            "forks",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--hide-rank",
            "--hide-rank",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--layout",
            "default",
            "--layout",
            "compact",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--count",
            "3",
            "--count",
            "4",
        ],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--count",
            "3",
            "--count",
            "4",
        ],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--exclude-fork",
            "--exclude-fork",
        ],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--no-exclude-fork",
            "--no-exclude-fork",
        ],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--exclude-fork",
            "--no-exclude-fork",
        ],
        vec![
            "gist",
            "octocat",
            "-o",
            out.as_str(),
            "--count",
            "2",
            "--count",
            "3",
        ],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--force",
            "--force",
        ],
    ];
    for args in &cases {
        assert_error(args);
    }

    let merged = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "theme=nord",
        "--query",
        "locale=ja",
    ]);
    assert_eq!(merged.options.theme, "nord");
    assert_eq!(merged.options.locale, Locale::parse("ja").unwrap());

    let duplicate = error_text(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "theme=nord",
        "--query",
        "theme=dracula",
    ]);
    assert!(duplicate.contains("duplicate"));

    assert_error(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "theme=nord&theme=dracula",
    ]);
}

#[test]
fn missing_values_and_arguments_are_rejected() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["unknown"],
        vec!["stats"],
        vec!["stats", "octocat"],
        vec!["stats", "octocat", "-o"],
        vec!["stats", "octocat", "-o", out.as_str(), "--theme"],
        vec!["stats", "octocat", "-o", out.as_str(), "--token-env"],
        vec!["stats", "octocat", "-o", out.as_str(), "--locale"],
        vec!["stats", "octocat", "-o", out.as_str(), "--bg"],
        vec!["stats", "octocat", "-o", out.as_str(), "--border"],
        vec!["stats", "octocat", "-o", out.as_str(), "--title-color"],
        vec!["stats", "octocat", "-o", out.as_str(), "--text-color"],
        vec!["stats", "octocat", "-o", out.as_str(), "--icon-color"],
        vec!["stats", "octocat", "-o", out.as_str(), "--query"],
        vec!["stats", "octocat", "-o", out.as_str(), "--timeout"],
        vec!["stats", "octocat", "-o", out.as_str(), "--hide"],
        vec!["stats", "octocat", "-o", out.as_str(), "--layout"],
        vec!["stats", "octocat", "-o", out.as_str(), "--count"],
        vec!["languages", "octocat", "-o", out.as_str(), "--count"],
        vec!["gist", "octocat", "-o", out.as_str(), "--count"],
        vec!["repo"],
        vec!["repo", "octocat", "-o", out.as_str()],
        vec!["repo", "octocat/Hello-World"],
        vec!["gist", "octocat"],
        vec!["stats", "octocat", "extra", "-o", out.as_str()],
        vec!["stats", "octocat", "-o", out.as_str(), "--unknown"],
        vec!["stats", "octocat", "-o", out.as_str(), "--the", "dracula"],
        vec!["stats", "octocat", "-o", out.as_str(), "--out", "other.svg"],
        vec!["stats", "octocat", "-o", out.as_str(), "--", "--force"],
        vec!["stats", "--", "octocat", "-o", out.as_str()],
    ];
    for args in &cases {
        assert_error(args);
    }

    let terminated = command(&["stats", "-o", out.as_str(), "--", "octocat"]);
    assert_eq!(terminated.options.kind, CardKind::Stats);
}

#[test]
fn bounded_numeric_and_title_options_validate_ranges() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    for value in ["1", "120"] {
        let parsed = command(&["stats", "octocat", "-o", out.as_str(), "--timeout", value]);
        assert_eq!(
            parsed.options.timeout,
            Duration::from_secs(value.parse::<u64>().unwrap())
        );
    }
    for value in ["0", "121", "-1", "1.5", "+20", "", " 20"] {
        let arg = format!("--timeout={value}");
        assert_error(&["stats", "octocat", "-o", out.as_str(), arg.as_str()]);
    }

    for subcommand in ["languages", "gist"] {
        for value in ["1", "10"] {
            let parsed = command(&[subcommand, "octocat", "-o", out.as_str(), "--count", value]);
            assert_eq!(parsed.options.count, Some(value.parse::<u8>().unwrap()));
        }
        for value in ["0", "11", "-1", "1.5", "+5", ""] {
            let arg = format!("--count={value}");
            assert_error(&[subcommand, "octocat", "-o", out.as_str(), arg.as_str()]);
        }
    }

    for value in ["1", "10"] {
        let parsed = command(&["stats", "octocat", "-o", out.as_str(), "--count", value]);
        assert!(parsed.options.count.is_none());
    }
    for value in ["0", "11"] {
        let arg = format!("--count={value}");
        assert_error(&["stats", "octocat", "-o", out.as_str(), arg.as_str()]);
    }

    let empty_title = command(&["stats", "octocat", "-o", out.as_str(), "--title", ""]);
    assert_eq!(empty_title.options.title.as_deref(), Some(""));

    let max_title = "é".repeat(120);
    let max_parsed = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--title",
        max_title.as_str(),
    ]);
    assert_eq!(
        max_parsed.options.title.as_deref(),
        Some(max_title.as_str())
    );

    let over_title = "é".repeat(121);
    let over_text = error_text(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--title",
        over_title.as_str(),
    ]);
    assert!(over_text.contains("120"));

    for value in ["line\nbreak", "tab\there", "\u{1b}", "\u{7f}"] {
        let text = error_text(&["stats", "octocat", "-o", out.as_str(), "--title", value]);
        assert!(text.contains("control"));
    }

    for value in ["GITHUB_TOKEN", "A", "A_1"] {
        let parsed = command(&["stats", "octocat", "-o", out.as_str(), "--token-env", value]);
        assert_eq!(parsed.options.token_env, value);
    }
    let max_token_env = format!("A{}", "B".repeat(63));
    let max_parsed = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--token-env",
        max_token_env.as_str(),
    ]);
    assert_eq!(max_parsed.options.token_env, max_token_env);

    for value in [
        "github_token",
        "_TOKEN",
        "1TOKEN",
        "TOKEN-NAME",
        "ghp_abc",
        "",
    ] {
        let arg = format!("--token-env={value}");
        assert_error(&["stats", "octocat", "-o", out.as_str(), arg.as_str()]);
    }
    let too_long = format!("A{}", "B".repeat(64));
    let arg = format!("--token-env={too_long}");
    assert_error(&["stats", "octocat", "-o", out.as_str(), arg.as_str()]);
}

#[test]
fn invalid_choice_values_and_colors_and_hide_lists_are_rejected() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let theme = command(&["stats", "octocat", "-o", out.as_str(), "--theme", "DrAcUlA"]);
    assert_eq!(theme.options.theme, "dracula");
    for value in ["not_a_theme", ""] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--theme", value]);
    }

    for tag in ["en", "zh-CN", "ja"] {
        let parsed = command(&["stats", "octocat", "-o", out.as_str(), "--locale", tag]);
        assert_eq!(parsed.options.locale, Locale::parse(tag).unwrap());
    }
    for tag in ["fr", "zh-cn", ""] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--locale", tag]);
    }

    let compact = command(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--layout",
        "compact",
    ]);
    assert_eq!(compact.options.layout, Layout::parse("compact").unwrap());
    for value in ["wide", ""] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--layout", value]);
    }

    let color_cases = [
        ("--bg", "none"),
        ("--bg", "#12345"),
        ("--border", "transparent"),
        ("--title-color", "#12345"),
        ("--text-color", "#GGGGGG"),
        ("--icon-color", "#1234567"),
    ];
    for (option, value) in color_cases {
        assert_error(&["stats", "octocat", "-o", out.as_str(), option, value]);
    }

    for value in ["unknown", "stars,stars", "stars,", ",stars"] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--hide", value]);
    }
    for value in ["Rust,Rust", "Rust,", ",Rust", "Rust\nPython"] {
        assert_error(&["languages", "octocat", "-o", out.as_str(), "--hide", value]);
    }

    let empty_stats = command(&["stats", "octocat", "-o", out.as_str(), "--hide", ""]);
    assert!(!empty_stats.options.hidden_stats.stars);
    let empty_languages = command(&["languages", "octocat", "-o", out.as_str(), "--hide", ""]);
    assert!(empty_languages.options.hidden_languages.is_empty());
}

#[test]
fn output_path_and_force_rules_are_enforced() {
    let dir = tempdir().unwrap();

    let upper = svg_path(&dir, "CARD.SVG");
    let parsed = command(&["stats", "octocat", "--output", upper.as_str()]);
    assert_eq!(parsed.options.output, PathBuf::from(upper.as_str()));

    let bad_paths = [
        svg_path(&dir, "card.png"),
        svg_path(&dir, "card"),
        "-".to_owned(),
        String::new(),
    ];
    for path in &bad_paths {
        assert_error(&["stats", "octocat", "-o", path.as_str()]);
    }

    let existing = svg_path(&dir, "existing.svg");
    fs::write(&existing, b"old").unwrap();
    let existing_error = error_text(&["stats", "octocat", "-o", existing.as_str()]);
    assert!(existing_error.contains("--force"));
    let forced = command(&["stats", "octocat", "-o", existing.as_str(), "--force"]);
    assert!(forced.options.force);

    let fresh = svg_path(&dir, "fresh.svg");
    let fresh_parsed = command(&["stats", "octocat", "-o", fresh.as_str(), "--force"]);
    assert!(fresh_parsed.options.force);

    let folder = dir.path().join("folder.svg");
    fs::create_dir(&folder).unwrap();
    let folder = folder.to_string_lossy().into_owned();
    let folder_error = error_text(&["stats", "octocat", "-o", folder.as_str(), "--force"]);
    assert!(folder_error.contains("directory"));
}

#[cfg(unix)]
#[test]
fn symlink_output_is_rejected_even_with_force() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().unwrap();
    let target = dir.path().join("target.svg");
    fs::write(&target, b"old").unwrap();
    let link = dir.path().join("link.svg");
    symlink(&target, &link).unwrap();
    let link = link.to_string_lossy().into_owned();

    let text = error_text(&["stats", "octocat", "-o", link.as_str(), "--force"]);
    assert!(text.contains("symbolic link"));
}

#[test]
fn user_and_repository_identifiers_are_validated() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let max_user = "a".repeat(39);
    for user in ["a", "A", "octocat", "a-b-c", "0", max_user.as_str()] {
        let parsed = command(&["stats", user, "-o", out.as_str()]);
        assert_eq!(parsed.options.kind, CardKind::Stats);
    }

    let long_user = "a".repeat(40);
    for user in [
        "",
        "-octocat",
        "octocat-",
        "octo--cat",
        "octo_cat",
        "octo/cat",
        "octo cat",
        "é",
        long_user.as_str(),
    ] {
        assert_error(&["stats", user, "-o", out.as_str()]);
    }

    let repo_name_100 = "r".repeat(100);
    let valid_repo_100 = format!("octocat/{repo_name_100}");
    for repository in [
        "octocat/Hello-World",
        "a/b.c_d",
        "a/.github",
        "0/1",
        valid_repo_100.as_str(),
    ] {
        let parsed = command(&["repo", repository, "-o", out.as_str()]);
        assert_eq!(parsed.options.kind, CardKind::Repo);
    }

    let repo_name_101 = "r".repeat(101);
    let invalid_repo_101 = format!("octocat/{repo_name_101}");
    for repository in [
        "octocat",
        "octocat/",
        "/repo",
        "a/b/c",
        "-octo/repo",
        "octo-/repo",
        "octo--cat/repo",
        "octo/repo name",
        "octo/.",
        "octo/..",
        "octo/repö",
        invalid_repo_101.as_str(),
    ] {
        assert_error(&["repo", repository, "-o", out.as_str()]);
    }
}

#[test]
fn card_specific_cli_options_reject_wrong_card_kinds() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let cases: Vec<Vec<&str>> = vec![
        vec!["languages", "octocat", "-o", out.as_str(), "--hide-rank"],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--hide-rank",
        ],
        vec!["gist", "octocat", "-o", out.as_str(), "--hide-rank"],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--hide",
            "stars",
        ],
        vec!["gist", "octocat", "-o", out.as_str(), "--hide", "stars"],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--layout",
            "compact",
        ],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--layout",
            "compact",
        ],
        vec!["gist", "octocat", "-o", out.as_str(), "--layout", "compact"],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--count",
            "5",
        ],
        vec!["stats", "octocat", "-o", out.as_str(), "--exclude-fork"],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--exclude-fork",
        ],
        vec!["gist", "octocat", "-o", out.as_str(), "--exclude-fork"],
        vec!["stats", "octocat", "-o", out.as_str(), "--no-exclude-fork"],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--no-exclude-fork",
        ],
        vec!["gist", "octocat", "-o", out.as_str(), "--no-exclude-fork"],
    ];
    for args in &cases {
        assert_error(args);
    }
}

#[test]
fn query_errors_surface_through_cli() {
    let dir = tempdir().unwrap();
    let out = svg_path(&dir, "card.svg");

    let unknown = error_text(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "mystery=1",
    ]);
    assert!(unknown.contains("unknown"));
    assert_error(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "Theme=default",
    ]);

    for key in [
        "card_width",
        "card_height",
        "border_radius",
        "cache_seconds",
        "api_domain",
        "exclude",
        "custom_image",
    ] {
        let query = format!("{key}=1");
        let text = error_text(&[
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            query.as_str(),
        ]);
        assert!(text.contains("not supported"));
    }

    let wrong_kind_cases: Vec<Vec<&str>> = vec![
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            "show_owner=true",
        ],
        vec![
            "repo",
            "octocat/Hello-World",
            "-o",
            out.as_str(),
            "--query",
            "hide_rank=true",
        ],
        vec![
            "languages",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            "show_icons=true",
        ],
        vec![
            "gist",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            "hide=stars",
        ],
        vec![
            "stats",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            "langs_count=3",
        ],
        vec![
            "gist",
            "octocat",
            "-o",
            out.as_str(),
            "--query",
            "rank_icon=github",
        ],
    ];
    for args in &wrong_kind_cases {
        assert_error(args);
    }

    let size_weight = error_text(&[
        "languages",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "size_weight=0.5",
    ]);
    assert!(size_weight.contains("byte"));

    let count_private = error_text(&[
        "stats",
        "octocat",
        "-o",
        out.as_str(),
        "--query",
        "count_private=true",
    ]);
    assert!(count_private.contains("public"));

    for query in [
        "show=",
        "show=stars",
        "show=reviews,",
        "show=,reviews",
        "show=reviews,,issues",
    ] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--query", query]);
    }

    for query in [
        "custom_title=%",
        "custom_title=%2",
        "custom_title=%GG",
        "custom_title=%FF",
        "custom%5_title=x",
    ] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--query", query]);
    }

    for query in [
        "exclude_repo=repo,,other",
        "exclude_repo=owner/..",
        "exclude_repo=owner/na%24me",
    ] {
        assert_error(&["stats", "octocat", "-o", out.as_str(), "--query", query]);
    }

    for (subcommand, target) in [
        ("stats", "octocat"),
        ("languages", "octocat"),
        ("gist", "octocat"),
        ("repo", "octocat/Hello-World"),
    ] {
        let text = error_text(&[
            subcommand,
            target,
            "-o",
            out.as_str(),
            "--query",
            "username=hubot",
        ]);
        assert!(!text.is_empty());
    }
}
