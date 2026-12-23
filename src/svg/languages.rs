use crate::error::Result;
use crate::svg::common::{
    BODY_FONT_SIZE, CARD_PADDING, SMALL_FONT_SIZE, SvgDocument, attr, push_card_frame,
    push_card_title, push_text, truncate_to_width,
};
use crate::types::{
    CARD_WIDTH, CardDimensions, CommandOptions, LANGUAGES_HEIGHT, LanguagesData, ThemePalette,
};
pub fn render_languages(
    data: &LanguagesData,
    options: &CommandOptions,
    palette: ThemePalette,
) -> Result<String> {
    let palette = options.palette(palette);
    let dimensions = CardDimensions {
        width: CARD_WIDTH,
        height: LANGUAGES_HEIGHT,
    };
    let mut document = SvgDocument::new(dimensions)?;
    push_card_frame(&mut document, dimensions, palette)?;
    push_card_title(&mut document, options, dimensions.width, palette)?;
    if data.languages.is_empty() {
        push_text(
            &mut document,
            CARD_PADDING,
            90,
            BODY_FONT_SIZE,
            palette.text,
            None,
            options
                .locale
                .pick("No language data", "无语言数据", "言語データなし"),
        )?;
        return document.finish();
    }
    let row_height = ((LANGUAGES_HEIGHT - 70) / data.languages.len() as u32)
        .clamp(16, u32::from(options.line_height.max(20)));
    for (index, language) in data.languages.iter().enumerate() {
        let y = 72 + (index as u32) * row_height;
        let tenths = language.percent_tenths;
        let pct = format!("{}.{}%", tenths / 10, tenths % 10);
        push_text(
            &mut document,
            CARD_PADDING,
            y,
            BODY_FONT_SIZE,
            palette.text,
            None,
            &truncate_to_width(&language.name, 115, BODY_FONT_SIZE),
        )?;
        push_text(
            &mut document,
            425,
            y,
            SMALL_FONT_SIZE,
            palette.text,
            Some("end"),
            &pct,
        )?;
        if !options.hide_progress {
            push_progress_rect(&mut document, y, 250, palette.border.to_hex())?;
            let numerator = 250_u64 * u64::from(tenths.min(1000));
            let fill_width = ((numerator + 500) / 1000).min(250) as u32;
            if fill_width > 0 {
                push_progress_rect(&mut document, y, fill_width, palette.accent.to_hex())?;
            }
        }
    }
    document.finish()
}
fn push_progress_rect(document: &mut SvgDocument, y: u32, width: u32, fill: String) -> Result<()> {
    document.tag(
        "rect",
        &[
            attr("x", 150),
            attr("y", y + 4),
            attr("width", width),
            attr("height", 6),
            attr("rx", 3),
            attr("fill", fill),
        ],
        true,
    )
}
