use crate::error::Result;
use crate::svg::common::{
    BODY_FONT_SIZE, CARD_PADDING, SMALL_FONT_SIZE, SvgDocument, push_card_frame, push_card_title,
    push_text, truncate_to_width, wrap_to_width,
};
use crate::types::{
    CARD_WIDTH, CardDimensions, CommandOptions, DEFAULT_COUNT, GIST_BASE_HEIGHT, GIST_ITEM_HEIGHT,
    GistData, MAX_CARD_HEIGHT, MIN_CARD_HEIGHT, ThemePalette,
};
const GIST_DESCRIPTION_WIDTH: u32 = CARD_WIDTH - CARD_PADDING * 2 - 180;
pub fn render(data: &GistData, options: &CommandOptions, palette: ThemePalette) -> Result<String> {
    let palette = options.palette(palette);
    let limit = usize::from(options.effective_count().unwrap_or(DEFAULT_COUNT));
    let displayed_count = data.items.len().min(limit) as u32;
    let raw_height = GIST_BASE_HEIGHT + GIST_ITEM_HEIGHT * displayed_count;
    let height = raw_height.clamp(MIN_CARD_HEIGHT, MAX_CARD_HEIGHT);
    let dimensions = CardDimensions {
        width: CARD_WIDTH,
        height,
    };
    let mut document = SvgDocument::new(dimensions)?;
    push_card_frame(&mut document, dimensions, palette)?;
    push_card_title(&mut document, options, dimensions.width, palette)?;
    if displayed_count == 0 {
        push_text(
            &mut document,
            CARD_PADDING,
            80,
            BODY_FONT_SIZE,
            palette.text,
            None,
            options
                .locale
                .pick("No public gists", "无公开 Gist", "公開 Gist なし"),
        )?;
        return document.finish();
    }
    let description_lines = usize::from(options.description_lines_count.clamp(1, 5));
    for (index, item) in data.items.iter().take(limit).enumerate() {
        let row_top = 56 + (index as u32) * GIST_ITEM_HEIGHT;
        let name = truncate_to_width(&item.name, 168, BODY_FONT_SIZE);
        if !name.is_empty() {
            push_text(
                &mut document,
                CARD_PADDING,
                row_top + 18,
                BODY_FONT_SIZE,
                palette.text,
                None,
                &name,
            )?;
        }
        if let Some(language) = item.language.as_deref() {
            let text = truncate_to_width(language, 168, SMALL_FONT_SIZE);
            if !text.is_empty() {
                push_text(
                    &mut document,
                    CARD_PADDING,
                    row_top + 35,
                    SMALL_FONT_SIZE,
                    palette.accent,
                    None,
                    &text,
                )?;
            }
        }
        if let Some(description) = item.description.as_deref() {
            let lines = wrap_to_width(description, GIST_DESCRIPTION_WIDTH, description_lines);
            if !lines.is_empty() {
                let block_height = (lines.len() as u32) * SMALL_FONT_SIZE;
                let available = GIST_ITEM_HEIGHT.saturating_sub(block_height + 2);
                let first_baseline = row_top + available / 2 + SMALL_FONT_SIZE;
                for (line_index, line) in lines.iter().enumerate() {
                    let y = first_baseline + (line_index as u32) * SMALL_FONT_SIZE;
                    push_text(
                        &mut document,
                        CARD_PADDING + 180,
                        y,
                        SMALL_FONT_SIZE,
                        palette.text,
                        None,
                        line,
                    )?;
                }
            }
        }
    }
    document.finish()
}
