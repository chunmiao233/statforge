use std::collections::BTreeMap;
use std::time::Duration;

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::svg::render_card;
use crate::themes::find_theme;
use crate::types::{CardData, ColorOverrides, CommandOptions, StatsHidden, Target};

fn default_options(data: &CardData) -> CommandOptions {
    let kind = data.kind();
    CommandOptions {
        kind,
        target: Target::User(String::new()),
        output: "card.svg".into(),
        token_env: "GITHUB_TOKEN".into(),
        theme: "default".into(),
        title: None,
        hide_title: false,
        locale: Default::default(),
        layout: Default::default(),
        hide_rank: false,
        rank_icon: Default::default(),
        count: None,
        exclude_fork: kind.exclude_fork_default(),
        hide_progress: false,
        show_owner: false,
        show_icons: false,
        line_height: 25,
        description_lines_count: 2,
        exclude_repos: Vec::new(),
        hidden_stats: StatsHidden::default(),
        hidden_languages: Vec::new(),
        colors: ColorOverrides::default(),
        force: false,
        timeout: Duration::from_secs(20),
    }
}

fn stats_card() -> CardData {
    CardData::Stats(Default::default())
}

fn languages_card() -> CardData {
    let mut data = CardData::Languages(Default::default());
    if let CardData::Languages(languages) = &mut data {
        for name in ["Rust", "Python", "Go"] {
            languages.languages.push(Default::default());
            let entry = languages.languages.last_mut().expect("language entry");
            entry.name = name.into();
        }
    }
    data
}

fn repo_card() -> CardData {
    CardData::Repo(Default::default())
}

fn gist_card(count: usize) -> CardData {
    let mut data = CardData::Gist(Default::default());
    if let CardData::Gist(gists) = &mut data {
        for _ in 0..count {
            gists.items.push(Default::default());
        }
    }
    data
}

fn validate_xml(svg: &str) {
    assert!(
        !svg.starts_with('\u{feff}'),
        "SVG must not start with a BOM"
    );
    assert!(
        svg.starts_with("<?xml"),
        "SVG must start with an XML declaration"
    );
    assert!(
        svg.bytes().all(|byte| byte == b'\n' || byte >= 0x20),
        "SVG must not contain control bytes other than LF"
    );

    let mut reader = Reader::from_str(svg);
    let mut saw_svg = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                if element.name().as_ref() == b"svg" {
                    saw_svg = true;
                }
                for attribute in element.attributes() {
                    let attribute = attribute.expect("invalid XML attribute");
                    attribute
                        .unescape_value()
                        .expect("invalid XML attribute value");
                }
            }
            Ok(Event::Text(text)) => {
                text.unescape().expect("invalid XML text");
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => panic!("XML parse error: {error}"),
        }
    }

    assert!(saw_svg, "SVG root element is missing");
}

fn root_attributes(svg: &str) -> BTreeMap<String, String> {
    let mut reader = Reader::from_str(svg);

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name().as_ref() == b"svg" => {
                let mut attributes = BTreeMap::new();
                for attribute in element.attributes() {
                    let attribute = attribute.expect("invalid root attribute");
                    let key = std::str::from_utf8(attribute.key.as_ref())
                        .expect("attribute key is not UTF-8")
                        .to_string();
                    let value = attribute
                        .unescape_value()
                        .expect("invalid attribute value")
                        .into_owned();
                    attributes.insert(key, value);
                }
                return attributes;
            }
            Ok(Event::Eof) => panic!("SVG root element is missing"),
            Ok(_) => {}
            Err(error) => panic!("XML parse error: {error}"),
        }
    }
}

fn parse_number(value: &str) -> f64 {
    value
        .trim_end_matches("px")
        .parse()
        .unwrap_or_else(|_| panic!("invalid numeric SVG attribute: {value}"))
}

fn assert_dimensions(svg: &str, expected_width: f64, expected_height: f64) {
    validate_xml(svg);

    let attributes = root_attributes(svg);
    assert_eq!(
        attributes.get("xmlns").map(String::as_str),
        Some("http://www.w3.org/2000/svg")
    );

    let width = attributes.get("width").expect("missing width attribute");
    let height = attributes.get("height").expect("missing height attribute");
    assert_eq!(parse_number(width), expected_width);
    assert_eq!(parse_number(height), expected_height);

    let view_box = attributes
        .get("viewBox")
        .expect("missing viewBox attribute");
    let values: Vec<f64> = view_box
        .split(|character: char| character.is_ascii_whitespace() || character == ',')
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.parse()
                .unwrap_or_else(|_| panic!("invalid viewBox value: {part}"))
        })
        .collect();
    assert_eq!(
        values,
        vec![0.0, 0.0, expected_width, expected_height],
        "unexpected viewBox: {view_box}"
    );
}

fn text_contents(svg: &str) -> Vec<String> {
    let mut reader = Reader::from_str(svg);
    let mut contents = Vec::new();
    let mut inside_text = false;
    let mut current = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.name().as_ref() == b"text" => {
                inside_text = true;
                current.clear();
            }
            Ok(Event::End(element)) if element.name().as_ref() == b"text" => {
                if inside_text {
                    contents.push(std::mem::take(&mut current));
                    inside_text = false;
                }
            }
            Ok(Event::Text(text)) if inside_text => {
                current.push_str(&text.unescape().expect("invalid escaped XML text"));
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => panic!("XML parse error: {error}"),
        }
    }

    contents
}

fn text_position(contents: &[String], needle: &str) -> usize {
    contents
        .iter()
        .position(|text| text.contains(needle))
        .unwrap_or_else(|| panic!("text {needle:?} was not rendered"))
}

fn assert_no_external_resources(svg: &str) {
    let lower = svg.to_ascii_lowercase();
    for forbidden in [
        "<script",
        "<image",
        "<foreignobject",
        "@import",
        "javascript:",
        "data:",
        "xlink:href",
    ] {
        assert!(
            !lower.contains(forbidden),
            "SVG contains forbidden token: {forbidden}"
        );
    }
    assert!(!svg.contains("api.github.com"), "API URL leaked into SVG");
}

#[test]
fn xml_escaping_is_valid_and_contains_no_active_content() {
    let data = stats_card();
    let mut options = default_options(&data);
    let malicious = r#"<script></script> & "quoted" 'single'"#;
    options.title = malicious.to_string().into();

    let svg = render_card(&data, &options).expect("render failed");
    validate_xml(&svg);
    assert_no_external_resources(&svg);

    let lower = svg.to_ascii_lowercase();
    assert!(!lower.contains("<script"), "raw script tag leaked into SVG");
    assert!(
        svg.contains("&lt;script&gt;"),
        "angle brackets were not escaped"
    );
    assert!(svg.contains("&amp;"), "ampersand was not escaped");
    assert!(
        text_contents(&svg)
            .iter()
            .any(|text| text.as_str() == malicious),
        "decoded title text did not survive XML escaping"
    );
}

#[test]
fn hidden_stats_field_is_absent_from_xml() {
    let data = stats_card();

    let mut visible_options = default_options(&data);
    visible_options.title = "Hidden Field Check".to_string().into();
    let visible = render_card(&data, &visible_options).expect("render failed");
    validate_xml(&visible);
    assert!(
        visible.to_ascii_lowercase().contains("stars"),
        "default stats card should contain the stars field"
    );

    let mut hidden_options = default_options(&data);
    hidden_options.title = "Hidden Field Check".to_string().into();
    hidden_options.hidden_stats.stars = true;
    let hidden = render_card(&data, &hidden_options).expect("render failed");
    validate_xml(&hidden);

    assert_ne!(visible, hidden, "hide option did not affect the SVG");
    assert!(
        !hidden.to_ascii_lowercase().contains("stars"),
        "hidden stars field still appeared in SVG"
    );
}

#[test]
fn card_dimensions_match_the_svg_contract() {
    let stats = stats_card();
    let stats_options = default_options(&stats);
    let stats_svg = render_card(&stats, &stats_options).expect("stats render failed");
    assert_dimensions(&stats_svg, 450.0, 195.0);

    let languages = languages_card();
    let languages_options = default_options(&languages);
    let languages_svg =
        render_card(&languages, &languages_options).expect("languages render failed");
    assert_dimensions(&languages_svg, 450.0, 195.0);

    let repo = repo_card();
    let repo_options = default_options(&repo);
    let repo_svg = render_card(&repo, &repo_options).expect("repo render failed");
    assert_dimensions(&repo_svg, 450.0, 120.0);

    let gists = gist_card(3);
    let gist_options = default_options(&gists);
    let gist_svg = render_card(&gists, &gist_options).expect("gist render failed");
    assert_dimensions(&gist_svg, 450.0, 80.0 + 52.0 * 3.0);
}

#[test]
fn languages_render_in_fixed_order() {
    let data = languages_card();
    let options = default_options(&data);
    let svg = render_card(&data, &options).expect("languages render failed");

    validate_xml(&svg);
    assert_no_external_resources(&svg);

    let contents = text_contents(&svg);
    let rust = text_position(&contents, "Rust");
    let python = text_position(&contents, "Python");
    let go = text_position(&contents, "Go");
    assert!(
        rust < python && python < go,
        "language render order changed: Rust={rust}, Python={python}, Go={go}"
    );
}

#[test]
fn rendering_is_byte_deterministic_for_every_card_kind() {
    let cards = [stats_card(), languages_card(), repo_card(), gist_card(3)];

    for data in &cards {
        let options = default_options(data);
        let first = render_card(data, &options).expect("first render failed");
        let second = render_card(data, &options).expect("second render failed");

        validate_xml(&first);
        assert_no_external_resources(&first);
        assert_eq!(
            first.as_bytes(),
            second.as_bytes(),
            "same input produced different SVG bytes"
        );
    }
}

#[test]
fn required_theme_snapshots_are_stable_and_distinct() {
    let data = stats_card();
    let themes = ["default", "dracula", "nord", "catppuccin_mocha"];
    let mut snapshots = Vec::with_capacity(themes.len());

    for theme in themes {
        assert!(
            find_theme(theme).is_some(),
            "required built-in theme is missing: {theme}"
        );

        let mut options = default_options(&data);
        options.theme = theme.into();
        options.title = "Theme Snapshot".to_string().into();

        let first = render_card(&data, &options).expect("theme render failed");
        let second = render_card(&data, &options).expect("repeat theme render failed");

        validate_xml(&first);
        assert_no_external_resources(&first);
        assert_eq!(first.as_bytes(), second.as_bytes());
        assert!(first.contains('#'), "theme colors were not emitted");
        snapshots.push((theme, first));
    }

    for (index, (left_theme, left_svg)) in snapshots.iter().enumerate() {
        for (right_theme, right_svg) in snapshots.iter().skip(index + 1) {
            assert_ne!(
                left_svg, right_svg,
                "theme snapshots must differ: {left_theme} vs {right_theme}"
            );
        }
    }
}
