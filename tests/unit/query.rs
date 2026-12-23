use crate::query::{ParsedQuery, QueryValues, parse_queries, parse_query};
use crate::types::{Background, CardKind, Color, Locale, RankIcon, StatsHidden};

const ALL_KINDS: [CardKind; 4] = [
    CardKind::Stats,
    CardKind::Languages,
    CardKind::Repo,
    CardKind::Gist,
];

const STATS_ONLY: &[CardKind] = &[CardKind::Stats];
const REPO_ONLY: &[CardKind] = &[CardKind::Repo];
const LANG_ONLY: &[CardKind] = &[CardKind::Languages];
const STATS_REPO: &[CardKind] = &[CardKind::Stats, CardKind::Repo];
const STATS_LANG: &[CardKind] = &[CardKind::Stats, CardKind::Languages];
const REPO_GIST: &[CardKind] = &[CardKind::Repo, CardKind::Gist];

fn parse_ok(kind: CardKind, query: &str) -> ParsedQuery {
    parse_query(kind, "octocat", query).unwrap()
}

fn err_message(kind: CardKind, query: &str) -> String {
    parse_query(kind, "octocat", query)
        .unwrap_err()
        .render_with_secret(None)
}

fn assert_error(kind: CardKind, query: &str) {
    assert!(
        parse_query(kind, "octocat", query).is_err(),
        "expected query `{query}` to be rejected"
    );
}

fn color(value: &str) -> Color {
    Color::parse(value).unwrap()
}

fn background(value: &str) -> Background {
    Background::parse(value).unwrap()
}

fn locale(value: &str) -> Locale {
    Locale::parse(value).unwrap()
}

fn rank_icon(value: &str) -> RankIcon {
    RankIcon::parse(value).unwrap()
}

#[test]
fn username_matches_target_and_defaults_for_every_card() {
    for kind in ALL_KINDS {
        let parsed = parse_query(kind, "octocat", "username=octocat").unwrap();
        assert_eq!(parsed.values, QueryValues::default());
        assert!(parsed.warnings.is_empty());
    }

    let encoded_key = parse_ok(CardKind::Stats, "user%6eame=octocat");
    assert_eq!(encoded_key.values, QueryValues::default());

    assert_error(CardKind::Stats, "username=hubot");
    assert_error(CardKind::Languages, "username=octocat-");
    assert_error(CardKind::Repo, "username=");
    assert_error(CardKind::Gist, "username=Octocat");
}

#[test]
fn global_keys_apply_to_every_card_kind() {
    let query = "username=octocat&hide_title=true&title_color=%23112233&\
text_color=%23aabbcc&bg_color=transparent&border_color=%23ffffff&\
theme=NORD&custom_title=Overview&locale=zh-CN";

    for kind in ALL_KINDS {
        let parsed = parse_ok(kind, query);
        assert_eq!(parsed.values.hide_title, Some(true));
        assert_eq!(parsed.values.colors.title, Some(color("#112233")));
        assert_eq!(parsed.values.colors.text, Some(color("#aabbcc")));
        assert_eq!(
            parsed.values.colors.background,
            Some(background("transparent"))
        );
        assert_eq!(parsed.values.colors.border, Some(color("#ffffff")));
        assert_eq!(parsed.values.theme.as_deref(), Some("nord"));
        assert_eq!(parsed.values.title.as_deref(), Some("Overview"));
        assert_eq!(parsed.values.locale, Some(locale("zh-CN")));
        assert!(parsed.warnings.is_empty());
    }
}

#[test]
fn color_overrides_and_transparent_background_parse() {
    let parsed = parse_ok(
        CardKind::Stats,
        "title_color=%23Aa0001&text_color=%23bB0002&\
bg_color=%230c0d0e&border_color=%23FfFfFf&icon_color=%23123456",
    );

    assert_eq!(parsed.values.colors.title, Some(color("#Aa0001")));
    assert_eq!(parsed.values.colors.text, Some(color("#bB0002")));
    assert_eq!(parsed.values.colors.background, Some(background("#0c0d0e")));
    assert_eq!(parsed.values.colors.border, Some(color("#FfFfFf")));
    assert_eq!(parsed.values.colors.icon, Some(color("#123456")));

    let transparent = parse_ok(CardKind::Languages, "bg_color=transparent");
    assert_eq!(
        transparent.values.colors.background,
        Some(background("transparent"))
    );
}

#[test]
fn invalid_colors_are_rejected() {
    for query in [
        "title_color=%2312345",
        "title_color=112233",
        "text_color=%23GGGGGG",
        "border_color=%23gggggg",
        "bg_color=none",
        "bg_color=%23123",
        "bg_color=%23GG0000",
        "icon_color=transparent",
        "icon_color=%231122",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn themes_and_locales_parse_and_reject_unknown_values() {
    for tag in ["en", "zh-CN", "ja"] {
        let query = format!("locale={tag}");
        let parsed = parse_ok(CardKind::Gist, &query);
        assert_eq!(parsed.values.locale, Some(locale(tag)));
    }

    let mixed_theme = parse_ok(CardKind::Gist, "theme=DrAcUlA");
    assert_eq!(mixed_theme.values.theme.as_deref(), Some("dracula"));

    let default_theme = parse_ok(CardKind::Stats, "theme=Default");
    assert_eq!(default_theme.values.theme.as_deref(), Some("default"));

    for query in [
        "locale=fr",
        "locale=zh-cn",
        "locale=",
        "theme=not_a_theme",
        "theme=",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn boolean_values_require_exact_lowercase_literals() {
    let stats = parse_ok(
        CardKind::Stats,
        "show_icons=false&hide_title=false&hide_rank=false&\
count_private=false&include_all_commits=false",
    );
    assert_eq!(stats.values.show_icons, Some(false));
    assert_eq!(stats.values.hide_title, Some(false));
    assert_eq!(stats.values.hide_rank, Some(false));
    assert!(stats.warnings.is_empty());

    let repo = parse_ok(
        CardKind::Repo,
        "show_icons=false&hide_title=false&show_owner=false",
    );
    assert_eq!(repo.values.show_icons, Some(false));
    assert_eq!(repo.values.hide_title, Some(false));
    assert_eq!(repo.values.show_owner, Some(false));

    let languages = parse_ok(CardKind::Languages, "hide_progress=false&hide_title=false");
    assert_eq!(languages.values.hide_progress, Some(false));
    assert_eq!(languages.values.hide_title, Some(false));

    let gist = parse_ok(CardKind::Gist, "hide_title=false");
    assert_eq!(gist.values.hide_title, Some(false));

    assert_error(CardKind::Stats, "show_icons=TRUE");
    assert_error(CardKind::Stats, "hide_title=False");
    assert_error(CardKind::Stats, "hide_rank=1");
    assert_error(CardKind::Stats, "count_private=maybe");
    assert_error(CardKind::Stats, "include_all_commits=yes");
    assert_error(CardKind::Languages, "hide_progress=TRUE");
    assert_error(CardKind::Repo, "show_owner=0");
    assert_error(CardKind::Gist, "hide_title=0");
}

#[test]
fn stats_hide_parses_all_keys_and_rejects_malformed_lists() {
    let parsed = parse_ok(
        CardKind::Stats,
        "hide=repositories,followers,following,stars,forks,contributions",
    );

    let expected = StatsHidden {
        repositories: true,
        followers: true,
        following: true,
        stars: true,
        forks: true,
        contributions: true,
    };
    assert_eq!(parsed.values.hidden_stats, Some(expected));

    let empty = parse_ok(CardKind::Stats, "hide=");
    assert_eq!(empty.values.hidden_stats, Some(StatsHidden::default()));

    for query in [
        "hide=repositories,,stars",
        "hide=repositories,repositories",
        "hide=repositories,unknown",
        "hide=stars,",
        "hide=,stars",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn language_hide_parses_utf8_names_and_rejects_duplicates() {
    let parsed = parse_ok(
        CardKind::Languages,
        "hide=Rust,Python,%E6%97%A5%E6%9C%AC%E8%AA%9E",
    );
    assert_eq!(
        parsed.values.hidden_languages,
        Some(vec![
            "Rust".to_owned(),
            "Python".to_owned(),
            "日本語".to_owned(),
        ])
    );

    let empty = parse_ok(CardKind::Languages, "hide=");
    assert_eq!(empty.values.hidden_languages, Some(Vec::<String>::new()));

    for query in [
        "hide=Rust,Rust",
        "hide=Rust,",
        "hide=,Rust",
        "hide=Rust%0APython",
    ] {
        assert_error(CardKind::Languages, query);
    }
}

#[test]
fn rank_icons_accept_only_documented_names() {
    for value in ["default", "github", "github_dark", "percentile"] {
        let query = format!("rank_icon={value}");
        let parsed = parse_ok(CardKind::Stats, &query);
        assert_eq!(parsed.values.rank_icon, Some(rank_icon(value)));
    }

    for value in ["github_light", "octocat", ""] {
        let query = format!("rank_icon={value}");
        assert_error(CardKind::Stats, &query);
    }
}

#[test]
fn line_height_and_count_bounds_are_enforced() {
    for kind in [CardKind::Stats, CardKind::Languages] {
        for value in ["20", "25", "40"] {
            let query = format!("line_height={value}");
            let parsed = parse_ok(kind, &query);
            assert_eq!(
                parsed.values.line_height,
                Some(value.parse::<u8>().unwrap())
            );
        }
        for value in ["19", "41", "0", "-1", "25.0", "%2B25", ""] {
            let query = format!("line_height={value}");
            assert_error(kind, &query);
        }
    }

    for value in ["1", "5", "10"] {
        let query = format!("langs_count={value}");
        let parsed = parse_ok(CardKind::Languages, &query);
        assert_eq!(
            parsed.values.langs_count,
            Some(value.parse::<u8>().unwrap())
        );
    }
    for value in ["0", "11", "-1", "1.0", "%2B5", ""] {
        let query = format!("langs_count={value}");
        assert_error(CardKind::Languages, &query);
    }

    for kind in [CardKind::Repo, CardKind::Gist] {
        for value in ["1", "2", "5"] {
            let query = format!("description_lines_count={value}");
            let parsed = parse_ok(kind, &query);
            assert_eq!(
                parsed.values.description_lines_count,
                Some(value.parse::<u8>().unwrap())
            );
        }
        for value in ["0", "6", "-1", "2.0", "%2B2", ""] {
            let query = format!("description_lines_count={value}");
            assert_error(kind, &query);
        }
    }
}

#[test]
fn card_specific_keys_are_rejected_on_wrong_card_kinds() {
    let cases: [(&str, &str, &[CardKind]); 14] = [
        ("show_icons", "true", STATS_REPO),
        ("hide", "stars", STATS_LANG),
        ("hide_rank", "true", STATS_ONLY),
        ("rank_icon", "github", STATS_ONLY),
        ("line_height", "25", STATS_LANG),
        ("icon_color", "%23112233", STATS_REPO),
        ("count_private", "false", STATS_ONLY),
        ("include_all_commits", "true", STATS_ONLY),
        ("langs_count", "5", LANG_ONLY),
        ("hide_progress", "true", LANG_ONLY),
        ("exclude_repo", "octocat", STATS_LANG),
        ("show_owner", "true", REPO_ONLY),
        ("description_lines_count", "2", REPO_GIST),
        ("show", "reviews", STATS_ONLY),
    ];

    for (key, value, allowed) in cases {
        let query = format!("{key}={value}");
        for kind in ALL_KINDS {
            let result = parse_query(kind, "octocat", &query);
            if allowed.contains(&kind) {
                assert!(
                    result.is_ok(),
                    "expected `{query}` to be accepted for its card kind"
                );
            } else {
                assert!(
                    result.is_err(),
                    "expected `{query}` to be rejected on the wrong card kind"
                );
            }
        }
    }
}

#[test]
fn count_private_only_accepts_false() {
    let parsed = parse_ok(CardKind::Stats, "count_private=false");
    assert!(parsed.warnings.is_empty());

    let message = err_message(CardKind::Stats, "count_private=true");
    assert!(message.contains("public"));
    assert_error(CardKind::Stats, "count_private=maybe");
}

#[test]
fn include_all_commits_warns_without_faking_metrics() {
    let disabled = parse_ok(CardKind::Stats, "include_all_commits=false");
    assert!(disabled.warnings.is_empty());

    let enabled = parse_ok(CardKind::Stats, "include_all_commits=true");
    assert_eq!(enabled.warnings.len(), 1);

    assert_error(CardKind::Stats, "include_all_commits=not-bool");
}

#[test]
fn show_accepts_only_supported_metric_names() {
    let all_metrics = parse_ok(
        CardKind::Stats,
        "show=reviews,discussions,prs_merged,prs_merged_percentage,issues,contribs",
    );
    assert_eq!(all_metrics.warnings.len(), 1);

    let single = parse_ok(CardKind::Stats, "show=reviews");
    assert_eq!(single.warnings.len(), 1);

    for query in [
        "show=",
        "show=reviews,",
        "show=,reviews",
        "show=reviews,,issues",
        "show=stars",
        "show=reviews+discussions",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn exclude_repo_accepts_plain_and_qualified_repository_names() {
    let parsed = parse_ok(CardKind::Stats, "exclude_repo=octocat/Demo,plain-repo");
    assert_eq!(
        parsed.values.exclude_repos,
        Some(vec!["octocat/Demo".to_owned(), "plain-repo".to_owned()])
    );

    let encoded = parse_ok(CardKind::Languages, "exclude_repo=octocat%2FDemo%2Cplain");
    assert_eq!(
        encoded.values.exclude_repos,
        Some(vec!["octocat/Demo".to_owned(), "plain".to_owned()])
    );

    let empty = parse_ok(CardKind::Stats, "exclude_repo=");
    assert_eq!(empty.values.exclude_repos, Some(Vec::<String>::new()));

    for query in [
        "exclude_repo=repo,,other",
        "exclude_repo=,repo",
        "exclude_repo=-bad/repo",
        "exclude_repo=owner-/repo",
        "exclude_repo=own--er/repo",
        "exclude_repo=owner/repo/extra",
        "exclude_repo=owner/..",
        "exclude_repo=owner/.",
        "exclude_repo=owner/re%20po",
        "exclude_repo=owner/na%24me",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn size_weight_is_rejected() {
    let message = err_message(CardKind::Languages, "size_weight=0.5");
    assert!(message.contains("byte"));

    for kind in [CardKind::Stats, CardKind::Repo, CardKind::Gist] {
        assert_error(kind, "size_weight=0.5");
    }
}

#[test]
fn custom_title_validates_length_and_controls_after_decoding() {
    let empty = parse_ok(CardKind::Stats, "custom_title=");
    assert_eq!(empty.values.title.as_deref(), Some(""));

    let mut max_ascii = String::from("custom_title=");
    max_ascii.push_str(&"a".repeat(120));
    let parsed = parse_ok(CardKind::Stats, &max_ascii);
    assert_eq!(parsed.values.title, Some("a".repeat(120)));

    let mut over_ascii = String::from("custom_title=");
    over_ascii.push_str(&"a".repeat(121));
    assert_error(CardKind::Stats, &over_ascii);

    let mut max_unicode = String::from("custom_title=");
    max_unicode.push_str(&"%C3%A9".repeat(120));
    let parsed = parse_ok(CardKind::Stats, &max_unicode);
    assert_eq!(parsed.values.title, Some("é".repeat(120)));

    let mut over_unicode = String::from("custom_title=");
    over_unicode.push_str(&"%C3%A9".repeat(121));
    assert_error(CardKind::Stats, &over_unicode);

    for query in [
        "custom_title=a%0Ab",
        "custom_title=a%00b",
        "custom_title=a%7Fb",
        "custom_title=%09",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn query_decoding_handles_plus_percent_and_utf8() {
    let parsed = parse_ok(
        CardKind::Gist,
        "custom_title=One+two%20three%2Ffour%26five%3Dsix",
    );
    assert_eq!(
        parsed.values.title.as_deref(),
        Some("One two three/four&five=six")
    );

    let encoded_key = parse_ok(CardKind::Stats, "custom%5Ftitle=Percent%20encoded");
    assert_eq!(encoded_key.values.title.as_deref(), Some("Percent encoded"));

    let unicode = parse_ok(CardKind::Stats, "custom_title=%E4%B8%AD%E6%96%87+Stats");
    assert_eq!(unicode.values.title.as_deref(), Some("中文 Stats"));

    let mixed_hex = parse_ok(CardKind::Stats, "custom_title=A%2fb%2Fc");
    assert_eq!(mixed_hex.values.title.as_deref(), Some("A/b/c"));
}

#[test]
fn malformed_percent_encoding_and_utf8_are_rejected() {
    for query in [
        "custom_title=%",
        "custom_title=%2",
        "custom_title=%GG",
        "custom_title=ok%",
        "custom%5_title=x",
        "custom_title=%FF",
        "custom_title=%C3%28",
        "custom_title=%E4%B8",
        "custom_title=%ED%A0%80",
        "%FF=value",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn query_syntax_requires_nonempty_key_value_segments() {
    for query in [
        "",
        "&",
        "hide_title=true&",
        "&hide_title=true",
        "hide_title=true&&hide_rank=true",
        "hide_title",
        "=true",
        "hide_title=true=extra",
    ] {
        assert_error(CardKind::Stats, query);
    }

    assert!(parse_queries(CardKind::Stats, "octocat", ["theme=nord", ""]).is_err());
}

#[test]
fn duplicate_keys_are_rejected_within_and_across_queries() {
    for query in [
        "hide_title=true&hide_title=false",
        "theme=nord&theme=dracula",
        "custom%5Ftitle=A&custom_title=B",
        "username=octocat&username=octocat",
    ] {
        assert_error(CardKind::Stats, query);
    }

    let message = parse_queries(CardKind::Stats, "octocat", ["locale=en", "locale=ja"])
        .unwrap_err()
        .render_with_secret(None);
    assert!(message.contains("duplicate"));

    let username_message = parse_queries(
        CardKind::Stats,
        "octocat",
        ["username=octocat", "username=octocat"],
    )
    .unwrap_err()
    .render_with_secret(None);
    assert!(username_message.contains("duplicate"));
}

#[test]
fn unknown_and_case_mismatched_parameters_are_rejected() {
    let message = err_message(CardKind::Stats, "mystery=1");
    assert!(message.contains("unknown"));

    for query in [
        "mystery=1",
        "Theme=default",
        "HIDE_TITLE=true",
        "Username=octocat",
    ] {
        assert_error(CardKind::Stats, query);
    }
}

#[test]
fn explicitly_unsupported_legacy_parameters_are_rejected_for_every_card() {
    let keys = [
        "card_width",
        "card_height",
        "border_radius",
        "cache_seconds",
        "api_domain",
        "exclude",
        "custom_image",
    ];

    for key in keys {
        for kind in ALL_KINDS {
            let query = format!("{key}=1");
            let message = err_message(kind, &query);
            assert!(
                message.contains(key),
                "expected error for `{key}` to name the parameter"
            );
            assert!(message.contains("not supported"));
        }
    }
}

#[test]
fn repeated_query_arguments_merge_and_empty_iterator_is_default() {
    let empty = parse_queries(CardKind::Stats, "octocat", std::iter::empty::<&str>()).unwrap();
    assert_eq!(empty.values, QueryValues::default());

    let merged = parse_queries(CardKind::Stats, "octocat", ["theme=nord", "locale=ja"]).unwrap();
    assert_eq!(merged.values.theme.as_deref(), Some("nord"));
    assert_eq!(merged.values.locale, Some(locale("ja")));
}
