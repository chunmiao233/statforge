use crate::error::{Error, Result};
use crate::types::{Background, CardDimensions, Color, CommandOptions, ThemePalette};
use quick_xml::events::{
    BytesDecl, BytesEnd, BytesStart, BytesText,
    Event::{self, Empty, Start},
};
use quick_xml::{Reader, Writer};
pub const FONT_STACK: &str = "system-ui, -apple-system, Segoe UI, sans-serif";
pub const SMALL_FONT_SIZE: u32 = 10;
pub const BODY_FONT_SIZE: u32 = 12;
pub const TITLE_FONT_SIZE: u32 = 16;
pub const CARD_PADDING: u32 = 25;
pub const ICON_COLUMN_WIDTH: u32 = 24;
pub type SvgAttr = (&'static str, String);
pub fn attr(name: &'static str, value: impl ToString) -> SvgAttr {
    (name, value.to_string())
}
pub struct SvgDocument {
    writer: Writer<Vec<u8>>,
}
impl SvgDocument {
    pub fn new(dimensions: CardDimensions) -> Result<Self> {
        let (width, height) = (dimensions.width, dimensions.height);
        if !(100..=1200).contains(&width) || !(100..=1200).contains(&height) {
            return Err(Error::svg(
                "SVG width and height must be between 100 and 1200",
            ));
        }
        let writer = Writer::new(Vec::with_capacity(2048));
        let mut document = Self { writer };
        document.emit(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
        document.writer.get_mut().push(b'\n');
        let attrs = [
            attr("xmlns", "http://www.w3.org/2000/svg"),
            attr("width", width),
            attr("height", height),
            attr("viewBox", format!("0 0 {width} {height}")),
            attr("font-family", FONT_STACK),
        ];
        document.tag("svg", &attrs, false)?;
        Ok(document)
    }
    pub fn tag(&mut self, tag: &'static str, attrs: &[SvgAttr], empty: bool) -> Result<()> {
        let mut start = BytesStart::new(tag);
        for (name, value) in attrs {
            start.push_attribute((*name, value.as_str()));
        }
        self.emit(if empty { Empty(start) } else { Start(start) })
    }
    pub fn text(&mut self, tag: &'static str, attrs: &[SvgAttr], content: &str) -> Result<()> {
        self.tag(tag, attrs, false)?;
        self.emit(Event::Text(BytesText::new(&sanitize_xml_text(content))))?;
        self.emit(Event::End(BytesEnd::new(tag)))
    }
    pub fn finish(mut self) -> Result<String> {
        self.emit(Event::End(BytesEnd::new("svg")))?;
        self.writer.get_mut().push(b'\n');
        let svg = String::from_utf8(self.writer.into_inner())
            .map_err(|_| Error::svg("generated SVG is not valid UTF-8"))?;
        validate_svg_xml(&svg).map(|()| svg)
    }
    fn emit(&mut self, event: Event<'_>) -> Result<()> {
        self.writer
            .write_event(event)
            .map_err(|_| Error::svg("SVG serialization failed"))
    }
}
pub fn validate_svg_xml(svg: &str) -> Result<()> {
    let mut reader = Reader::from_str(svg);
    let eof =
        std::iter::from_fn(|| reader.read_event().ok()).any(|event| matches!(event, Event::Eof));
    eof.then_some(())
        .ok_or_else(|| Error::svg("generated SVG failed XML validation"))
}
pub fn sanitize_xml_text(input: &str) -> String {
    let valid = |c: &char| !c.is_control() && *c != '\u{FFFE}' && *c != '\u{FFFF}';
    input.chars().filter(valid).collect()
}
fn max_chars_for_width(width: u32, size: u32) -> usize {
    usize::try_from(width / (size.max(SMALL_FONT_SIZE) * 3).div_ceil(5)).unwrap_or(usize::MAX)
}
pub fn truncate_to_width(input: &str, pixel_width: u32, font_size: u32) -> String {
    let cleaned = sanitize_xml_text(input);
    match max_chars_for_width(pixel_width, font_size) {
        0 => String::new(),
        limit if cleaned.chars().count() <= limit => cleaned,
        limit => cleaned.chars().take(limit - 1).chain(['…']).collect(),
    }
}
pub fn wrap_to_width(input: &str, pixel_width: u32, max_lines: usize) -> Vec<String> {
    let max_chars = max_chars_for_width(pixel_width, SMALL_FONT_SIZE).max(1);
    let characters: Vec<char> = sanitize_xml_text(input).chars().collect();
    let capacity = max_chars.saturating_mul(max_lines);
    let mut lines: Vec<String> = characters[..characters.len().min(capacity)]
        .chunks(max_chars)
        .map(|chunk| chunk.iter().collect())
        .collect();
    if let Some(last) = lines.last_mut().filter(|_| characters.len() > capacity) {
        last.pop();
        last.push('…');
    }
    lines
}
pub fn push_card_frame(
    document: &mut SvgDocument,
    dimensions: CardDimensions,
    palette: ThemePalette,
) -> Result<()> {
    let fill = match palette.background {
        Background::Transparent => "none".to_owned(),
        Background::Color(color) => color.to_hex(),
    };
    let attrs = [
        attr("x", 1),
        attr("y", 1),
        attr("width", dimensions.width.saturating_sub(2)),
        attr("height", dimensions.height.saturating_sub(2)),
        attr("rx", 6),
        attr("fill", fill),
        attr("stroke", palette.border.to_hex()),
        attr("stroke-width", 1),
    ];
    document.tag("rect", &attrs, true)
}
pub fn push_card_title(
    document: &mut SvgDocument,
    options: &CommandOptions,
    width: u32,
    palette: ThemePalette,
) -> Result<()> {
    let title = options.display_title().unwrap_or_default();
    let text = truncate_to_width(
        &title,
        width.saturating_sub(CARD_PADDING * 2),
        TITLE_FONT_SIZE,
    );
    if text.is_empty() {
        return Ok(());
    }
    let attrs = [
        attr("x", CARD_PADDING),
        attr("y", 33),
        attr("font-size", TITLE_FONT_SIZE.max(SMALL_FONT_SIZE)),
        attr("fill", palette.title.to_hex()),
    ];
    document.text("text", &attrs, &text)
}
pub fn push_text(
    document: &mut SvgDocument,
    x: u32,
    y: u32,
    font_size: u32,
    color: Color,
    anchor: Option<&str>,
    content: &str,
) -> Result<()> {
    let mut attributes = vec![
        attr("x", x),
        attr("y", y),
        attr("font-size", font_size.max(SMALL_FONT_SIZE)),
        attr("fill", color.to_hex()),
    ];
    attributes.extend(anchor.map(|anchor| attr("text-anchor", anchor)));
    document.text("text", &attributes, content)
}
