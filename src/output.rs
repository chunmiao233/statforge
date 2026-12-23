use crate::error::{Error, Result};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const MIN_CARD_SIZE: f64 = 100.0;
const MAX_CARD_SIZE: f64 = 1200.0;
const FORBIDDEN_ELEMENTS: &str = concat!(
    "script image feimage foreignobject iframe object embed link ",
    "animate set font font-face font-face-uri glyph"
);
const RESOURCE_ATTRIBUTES: &str = concat!(
    "fill stroke filter clip-path mask marker-start marker-mid marker-end ",
    "cursor color-profile background background-image"
);
pub fn validate_output(path: &Path, force: bool) -> Result<()> {
    validate_path(path)?;
    validate_target(path, force)
}
pub fn write_svg(path: &Path, svg: &str, force: bool) -> Result<()> {
    validate_output(path, force)?;
    validate_svg(svg)?;
    write_atomic(path, svg.as_bytes(), force)
}
fn validate_path(path: &Path) -> Result<()> {
    if path.as_os_str() == OsStr::new("-") {
        return Err(Error::args("output path must not be '-'"));
    }
    let ext = path.extension().and_then(OsStr::to_str);
    if ext.is_none_or(|e| !e.eq_ignore_ascii_case("svg")) {
        return Err(Error::args("output path must end with .svg"));
    }
    Ok(())
}
fn validate_target(path: &Path, force: bool) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Error::io(format!("cannot inspect output path: {error}"))),
    };
    let kind = metadata.file_type();
    if kind.is_symlink() {
        return Err(Error::args(
            "refusing symlink output path: output path is a symbolic link; choose a regular .svg file path",
        ));
    }
    if !kind.is_file() {
        return Err(Error::args(
            "refusing directory or special output; choose a regular .svg file path",
        ));
    }
    if !force {
        return Err(Error::args("output exists; pass --force to replace"));
    }
    Ok(())
}
fn write_atomic(path: &Path, bytes: &[u8], force: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|candidate| !candidate.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !context(fs::metadata(parent), "cannot access output directory")?.is_dir() {
        return Err(Error::io("output parent is not a directory"));
    }
    let mut temporary = context(tempfile::NamedTempFile::new_in(parent), "tempfile failed")?;
    context(temporary.write_all(bytes), "cannot write temporary SVG")?;
    context(temporary.flush(), "cannot flush temporary SVG")?;
    context(temporary.as_file().sync_all(), "cannot sync temporary SVG")?;
    validate_target(path, force)?;
    let published = if force {
        temporary.persist(path)
    } else {
        temporary.persist_noclobber(path)
    };
    published
        .map(|_| ())
        .map_err(|error| Error::io(format!("cannot publish SVG: {}", error.error)))
}
fn context<T>(result: io::Result<T>, message: &str) -> Result<T> {
    result.map_err(|error| Error::io(format!("{message}: {error}")))
}
fn ensure(condition: bool, message: &'static str) -> Result<()> {
    condition.then_some(()).ok_or_else(|| Error::svg(message))
}
pub fn validate_svg(svg: &str) -> Result<()> {
    ensure(!svg.is_empty(), "empty SVG document")?;
    ensure(
        !svg.starts_with('\u{feff}'),
        "SVG must not contain a UTF-8 BOM",
    )?;
    ensure(!svg.contains('\r'), "SVG must use LF line endings")?;
    ensure(!has_forbidden_control(svg), "illegal control character")?;
    let line = svg.split('\n').next().unwrap_or(svg);
    let compact = line
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
        .replace('\'', "\"");
    let sep = line.len() > 5 && line.as_bytes()[5].is_ascii_whitespace();
    ensure(
        line.starts_with("<?xml")
            && sep
            && compact.ends_with("?>")
            && compact.contains("version=\"1.0\"")
            && compact.contains("encoding=\"utf-8\""),
        "invalid XML declaration",
    )?;
    validate_svg_markup(svg)
}
fn validate_svg_markup(svg: &str) -> Result<()> {
    let mut reader = Reader::from_reader(svg.as_bytes());
    let mut buffer = Vec::new();
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let (mut declared, mut root_seen) = (false, false);
    loop {
        buffer.clear();
        let read = reader.read_event_into(&mut buffer);
        let event = read.map_err(|_| Error::svg("bad XML"))?;
        let is_empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Decl(_) => {
                ensure(!declared && !root_seen, "misplaced declaration")?;
                declared = true;
            }
            Event::Start(start) | Event::Empty(start) => {
                let is_root = stack.is_empty();
                check_element(&start, is_root, root_seen)?;
                root_seen |= is_root;
                if !is_empty {
                    stack.push(start.name().as_ref().to_vec());
                }
            }
            Event::End(end) => {
                let closing = stack
                    .pop()
                    .ok_or_else(|| Error::svg("unexpected closing element"))?;
                ensure(closing.as_slice() == end.name().as_ref(), "must match")?;
            }
            Event::Text(text) => {
                let text = text.unescape();
                let text = text.map_err(|_| Error::svg("bad text entity"))?;
                validate_content(&text, &stack, false)?;
            }
            Event::CData(data) => {
                let raw = data.into_inner();
                let text = std::str::from_utf8(raw.as_ref());
                let text = text.map_err(|_| Error::svg("bad UTF-8"))?;
                validate_content(text, &stack, true)?;
            }
            Event::Comment(_) => {}
            Event::PI(_) => return Err(Error::svg("processing instruction forbidden")),
            Event::DocType(_) => return Err(Error::svg("DOCTYPE is forbidden")),
            Event::Eof => break,
        }
    }
    ensure(declared && root_seen && stack.is_empty(), "incomplete SVG")
}
fn check_element(start: &BytesStart<'_>, is_root: bool, root_used: bool) -> Result<()> {
    let raw = start.name();
    let raw = raw.as_ref();
    if is_root {
        ensure(!root_used && raw == b"svg", "one svg root required")?;
    } else {
        ensure(!listed(local_name(raw), FORBIDDEN_ELEMENTS), "not allowed")?;
    }
    inspect_attributes(start, is_root)
}
fn validate_content(text: &str, stack: &[Vec<u8>], cdata: bool) -> Result<()> {
    ensure(!has_forbidden_control(text), "control in text")?;
    if stack.is_empty() {
        ensure(!cdata, "CDATA is not allowed outside the SVG root")?;
        ensure(
            text.bytes()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'\n')),
            "text is not allowed outside the SVG root",
        )?;
    } else if stack
        .iter()
        .any(|name| local_name(name).eq_ignore_ascii_case(b"style"))
    {
        validate_css(text)?;
    }
    Ok(())
}
fn inspect_attributes(start: &BytesStart<'_>, is_root: bool) -> Result<()> {
    let (mut xmlns, mut width, mut height, mut view_box) = (false, false, false, false);
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute.map_err(|_| Error::svg("bad attribute"))?;
        let key = attribute.key.as_ref();
        let value = attribute.unescape_value();
        let value = value.map_err(|_| Error::svg("invalid value"))?;
        let value = value.as_ref();
        ensure(!has_forbidden_control(value), "illegal control")?;
        if key == &b"xmlns"[..] || key.starts_with(b"xmlns:") {
            if is_root && key == &b"xmlns"[..] {
                ensure(value == SVG_NAMESPACE, "wrong SVG namespace")?;
                xmlns = true;
            }
            continue;
        }
        validate_attribute(key, local_name(key), value)?;
        if is_root && key == &b"width"[..] {
            validate_dimension(value)?;
            width = true;
        } else if is_root && key == &b"height"[..] {
            validate_dimension(value)?;
            height = true;
        } else if is_root && key == &b"viewBox"[..] {
            validate_view_box(value)?;
            view_box = true;
        }
    }
    let root_ok = xmlns && width && height && view_box;
    ensure(!is_root || root_ok, "missing root attributes")?;
    Ok(())
}
fn validate_attribute(key: &[u8], local: &[u8], value: &str) -> Result<()> {
    let forbidden = key.eq_ignore_ascii_case(b"xml:base")
        || (local.len() >= 2 && local[..2].eq_ignore_ascii_case(b"on"))
        || local.eq_ignore_ascii_case(b"src")
        || local.eq_ignore_ascii_case(b"srcset")
        || (local.eq_ignore_ascii_case(b"href") && !value.trim_start().starts_with('#'))
        || (listed(local, RESOURCE_ATTRIBUTES) && has_forbidden_url(&value.to_ascii_lowercase()));
    ensure(!forbidden, "forbidden attribute")?;
    if local.eq_ignore_ascii_case(b"style") {
        validate_css(value)?;
    }
    Ok(())
}
fn listed(value: &[u8], names: &str) -> bool {
    names
        .split_ascii_whitespace()
        .any(|name| value.eq_ignore_ascii_case(name.as_bytes()))
}
fn local_name(name: &[u8]) -> &[u8] {
    name.iter()
        .rposition(|byte| *byte == b':')
        .map_or(name, |index| &name[index + 1..])
}
fn has_forbidden_control(value: &str) -> bool {
    value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
}
fn validate_css(value: &str) -> Result<()> {
    let lower = value.to_ascii_lowercase();
    let unsafe_css = "@import @font-face javascript: vbscript: expression( -moz-binding"
        .split_ascii_whitespace()
        .any(|token| lower.contains(token))
        || has_forbidden_url(&lower);
    ensure(!unsafe_css, "unsafe or external CSS in SVG")
}
fn has_forbidden_url(value: &str) -> bool {
    value.match_indices("url(").any(|(index, _)| {
        let after = &value[index + 4..];
        let end = after.find(')').unwrap_or(after.len());
        let target = after[..end].trim();
        let target = target.trim_matches(|c| c == '"' || c == '\'');
        !target.starts_with('#')
    })
}
fn validate_dimension(value: &str) -> Result<()> {
    let mut text = value.trim();
    if text.to_ascii_lowercase().ends_with("px") {
        text = &text[..text.len() - 2];
    }
    let valid = text.trim().parse::<f64>().ok().is_some_and(|number| {
        number.is_finite() && (MIN_CARD_SIZE..=MAX_CARD_SIZE).contains(&number)
    });
    ensure(valid, "invalid SVG root dimension")
}
fn validate_view_box(value: &str) -> Result<()> {
    let parsed: Option<Vec<f64>> = value
        .split(|character: char| character.is_ascii_whitespace() || character == ',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok().filter(|number| number.is_finite()))
        .collect();
    let valid = parsed.as_deref().is_some_and(|numbers| {
        numbers.len() == 4
            && (MIN_CARD_SIZE..=MAX_CARD_SIZE).contains(&numbers[2])
            && (MIN_CARD_SIZE..=MAX_CARD_SIZE).contains(&numbers[3])
    });
    ensure(valid, "invalid SVG viewBox")
}
