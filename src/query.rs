use crate::error::{Error, Result, Warning};
use crate::themes::find_theme;
use crate::types::{Background, CardKind, Color, ColorOverrides, Locale, RankIcon, StatsHidden};
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueryValues {
    pub show_icons: Option<bool>,
    pub hide_title: Option<bool>,
    pub hide_rank: Option<bool>,
    pub rank_icon: Option<RankIcon>,
    pub line_height: Option<u8>,
    pub colors: ColorOverrides,
    pub theme: Option<String>,
    pub title: Option<String>,
    pub locale: Option<Locale>,
    pub langs_count: Option<u8>,
    pub hide_progress: Option<bool>,
    pub hidden_stats: Option<StatsHidden>,
    pub hidden_languages: Option<Vec<String>>,
    pub exclude_repos: Option<Vec<String>>,
    pub show_owner: Option<bool>,
    pub description_lines_count: Option<u8>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    pub values: QueryValues,
    pub warnings: Vec<Warning>,
}
pub fn parse_query(kind: CardKind, expected_login: &str, query: &str) -> Result<ParsedQuery> {
    parse_queries(kind, expected_login, std::iter::once(query))
}
pub fn parse_queries<I, S>(kind: CardKind, expected_login: &str, queries: I) -> Result<ParsedQuery>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut seen = std::collections::HashSet::new();
    let mut values = QueryValues::default();
    let mut unsupported_metric = false;
    for query in queries {
        for segment in query.as_ref().split('&') {
            let (raw_key, raw_value) = segment
                .split_once('=')
                .ok_or_else(|| Error::args("query parameter must use key=value syntax"))?;
            let key = decode_component(raw_key)?;
            let value = decode_component(raw_value)?;
            if !seen.insert(key.clone()) {
                return Err(Error::args(format!("duplicate query parameter `{key}`")));
            }
            if !valid_for_card(kind, &key) {
                return Err(Error::args(format!(
                    "query parameter `{key}` is not valid for this card"
                )));
            }
            match key.as_str() {
                "username" => (value == expected_login).then_some(()).ok_or_else(|| {
                    Error::args("query `username` must match the positional target")
                })?,
                "hide_title" => values.hide_title = Some(parse_bool(&key, &value)?),
                "title_color" => values.colors.title = Some(parse_color(&key, &value)?),
                "text_color" => values.colors.text = Some(parse_color(&key, &value)?),
                "bg_color" => values.colors.background = Some(parse_background(&key, &value)?),
                "border_color" => values.colors.border = Some(parse_color(&key, &value)?),
                "theme" => {
                    let theme =
                        find_theme(&value).ok_or_else(|| Error::invalid_theme(&value, None))?;
                    values.theme = Some(theme.name.to_owned());
                }
                "custom_title" => {
                    if value.chars().count() > 120 || value.chars().any(char::is_control) {
                        return Err(Error::args("invalid title"));
                    }
                    values.title = Some(value);
                }
                "locale" => values.locale = Some(parse_locale(&value)?),
                "show_icons" => values.show_icons = Some(parse_bool(&key, &value)?),
                "hide" => match kind {
                    CardKind::Stats => values.hidden_stats = Some(parse_stats_hidden(&value)?),
                    CardKind::Languages => {
                        values.hidden_languages = Some(parse_hidden_languages(&value)?)
                    }
                    _ => {}
                },
                "hide_rank" => values.hide_rank = Some(parse_bool(&key, &value)?),
                "rank_icon" => {
                    let icon = RankIcon::parse(&value);
                    values.rank_icon =
                        Some(icon.ok_or_else(|| Error::args("invalid `rank_icon` value"))?);
                }
                "line_height" => values.line_height = Some(parse_bounded_u8(&key, &value, 20, 40)?),
                "icon_color" => values.colors.icon = Some(parse_color(&key, &value)?),
                "count_private" => {
                    if parse_bool(&key, &value)? {
                        return Err(Error::args(
                            "`count_private=true` is not supported; statforge supports only public data and `count_private` only accepts false",
                        ));
                    }
                }
                "include_all_commits" => unsupported_metric |= parse_bool(&key, &value)?,
                "exclude_repo" => values.exclude_repos = Some(parse_exclude_repos(&value)?),
                "show" => unsupported_metric |= validate_show(&value)?,
                "langs_count" => values.langs_count = Some(parse_bounded_u8(&key, &value, 1, 10)?),
                "hide_progress" => values.hide_progress = Some(parse_bool(&key, &value)?),
                "size_weight" => {
                    return Err(Error::args(
                        "`size_weight` is not supported: languages are sorted by GitHub language bytes",
                    ));
                }
                "show_owner" => values.show_owner = Some(parse_bool(&key, &value)?),
                "description_lines_count" => {
                    values.description_lines_count = Some(parse_bounded_u8(&key, &value, 1, 5)?)
                }
                "card_width" | "card_height" | "border_radius" | "cache_seconds" | "api_domain"
                | "exclude" | "custom_image" => {
                    return Err(Error::args(format!(
                        "query parameter `{key}` is not supported"
                    )));
                }
                _ => return Err(Error::args(format!("unknown query parameter `{key}`"))),
            }
        }
    }
    let warnings = unsupported_metric
        .then_some(Warning::UnsupportedMetric(None))
        .into_iter()
        .collect();
    Ok(ParsedQuery { values, warnings })
}
fn valid_for_card(k: CardKind, key: &str) -> bool {
    use CardKind::{Gist, Languages, Repo, Stats};
    match key {
        "show_icons" | "icon_color" => matches!(k, Stats | Repo),
        "hide" | "line_height" | "exclude_repo" => matches!(k, Stats | Languages),
        "hide_rank" | "rank_icon" | "count_private" | "include_all_commits" | "show" => k == Stats,
        "langs_count" | "hide_progress" | "size_weight" => k == Languages,
        "show_owner" => k == Repo,
        "description_lines_count" => matches!(k, Repo | Gist),
        _ => true,
    }
}
fn parse_bool(key: &str, value: &str) -> Result<bool> {
    let parsed = value.parse::<bool>();
    parsed.map_err(|_| Error::args(format!("`{key}` must be `true` or `false`")))
}
fn parse_bounded_u8(key: &str, value: &str, min: u8, max: u8) -> Result<u8> {
    let fail = || Error::args(format!("`{key}` must be an integer from {min} to {max}"));
    let digits = value.bytes().all(|b| b.is_ascii_digit());
    let parsed = value.parse::<u8>().ok().filter(|n| (min..=max).contains(n));
    digits.then_some(parsed).flatten().ok_or_else(fail)
}
fn parse_color(key: &str, value: &str) -> Result<Color> {
    Color::parse(value).ok_or_else(|| Error::args(format!("`{key}` must use `#RRGGBB` format")))
}
fn parse_background(key: &str, value: &str) -> Result<Background> {
    Background::parse(value).ok_or_else(|| Error::args(format!("invalid `{key}` background")))
}
fn parse_locale(value: &str) -> Result<Locale> {
    Locale::parse(value).ok_or_else(|| Error::args("invalid locale"))
}
fn each_item(value: &str, f: impl FnMut(&str) -> Result<()>) -> Result<()> {
    if value.is_empty() {
        return Ok(());
    }
    value.split(',').try_for_each(f)
}
pub(crate) fn parse_stats_hidden(value: &str) -> Result<StatsHidden> {
    let mut hidden = StatsHidden::default();
    each_item(value, |item| {
        let flag = match item {
            "repositories" => &mut hidden.repositories,
            "followers" => &mut hidden.followers,
            "following" => &mut hidden.following,
            "stars" => &mut hidden.stars,
            "forks" => &mut hidden.forks,
            "contributions" => &mut hidden.contributions,
            _ => return Err(Error::args(format!("unknown stats hide key `{item}`"))),
        };
        if *flag {
            return Err(Error::args(format!(
                "`hide` contains duplicate key `{item}`"
            )));
        }
        *flag = true;
        Ok(())
    })?;
    Ok(hidden)
}
pub(crate) fn parse_hidden_languages(value: &str) -> Result<Vec<String>> {
    let mut items = Vec::new();
    each_item(value, |item| {
        if item.is_empty() {
            return Err(Error::args("`hide` contains an empty language name"));
        }
        if item.chars().any(char::is_control) {
            return Err(Error::args("`hide` language name is invalid"));
        }
        if items.iter().any(|existing| existing == item) {
            return Err(Error::args(format!(
                "`hide` contains duplicate language `{item}`"
            )));
        }
        items.push(item.to_owned());
        Ok(())
    })?;
    Ok(items)
}
fn parse_exclude_repos(value: &str) -> Result<Vec<String>> {
    let mut repos = Vec::new();
    each_item(value, |item| {
        if !valid_exclude_entry(item) {
            return Err(Error::args(format!(
                "invalid repository in `exclude_repo`: `{item}`"
            )));
        }
        repos.push(item.to_owned());
        Ok(())
    })?;
    Ok(repos)
}
fn valid_exclude_entry(value: &str) -> bool {
    value.split_once('/').map_or_else(
        || valid_repository_name(value),
        |(owner, repo)| !repo.contains('/') && valid_login(owner) && valid_repository_name(repo),
    )
}
pub(crate) fn valid_login(value: &str) -> bool {
    (1..=39).contains(&value.len())
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
pub(crate) fn valid_repository_name(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}
fn validate_show(value: &str) -> Result<bool> {
    const ALLOWED: [&str; 6] = [
        "reviews",
        "discussions",
        "prs_merged",
        "prs_merged_percentage",
        "issues",
        "contribs",
    ];
    let valid = value.split(',').all(|m| ALLOWED.contains(&m));
    valid
        .then_some(true)
        .ok_or_else(|| Error::args("invalid `show` metric"))
}
fn decode_component(input: &str) -> Result<String> {
    let mut bytes = input.bytes();
    let mut output = Vec::with_capacity(input.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = hex_value(bytes.next())
                .ok_or_else(|| Error::args("query has invalid percent encoding"))?;
            let low = hex_value(bytes.next())
                .ok_or_else(|| Error::args("query has invalid percent encoding"))?;
            output.push((high << 4) | low);
        } else {
            output.push(if byte == b'+' { b' ' } else { byte });
        }
    }
    String::from_utf8(output).map_err(|_| Error::args("query component is not valid UTF-8"))
}
fn hex_value(byte: Option<u8>) -> Option<u8> {
    byte.and_then(|b| (b as char).to_digit(16)).map(|d| d as u8)
}
