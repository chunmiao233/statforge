use crate::error::Result;
use crate::svg::common::{
    BODY_FONT_SIZE, CARD_PADDING, ICON_COLUMN_WIDTH, SMALL_FONT_SIZE, SvgDocument, attr,
    push_card_frame, push_card_title, push_text, truncate_to_width, wrap_to_width,
};
use crate::types::{
    CARD_WIDTH, CardDimensions, CommandOptions, REPO_HEIGHT, RepoData, ThemePalette,
};
pub fn render_repo(
    data: &RepoData,
    options: &CommandOptions,
    palette: ThemePalette,
) -> Result<String> {
    let palette = options.palette(palette);
    let dimensions = CardDimensions {
        width: CARD_WIDTH,
        height: REPO_HEIGHT,
    };
    let mut document = SvgDocument::new(dimensions)?;
    push_card_frame(&mut document, dimensions, palette)?;
    push_card_title(&mut document, options, dimensions.width, palette)?;
    let content_width = dimensions.width.saturating_sub(CARD_PADDING * 2);
    let mut repository = data.name.clone();
    if options.show_owner {
        repository = format!("{}/{}", data.owner, data.name);
    }
    if !repository.is_empty() {
        push_text(
            &mut document,
            CARD_PADDING,
            52,
            13,
            palette.accent,
            None,
            &truncate_to_width(&repository, content_width, 13),
        )?;
    }
    if let Some(description) = data.description.as_deref() {
        let max_lines = usize::from(options.description_lines_count.clamp(1, 5));
        let lines = wrap_to_width(description, content_width, max_lines);
        for (index, line) in lines.iter().enumerate() {
            push_text(
                &mut document,
                CARD_PADDING,
                66 + (index as u32) * 10,
                SMALL_FONT_SIZE,
                palette.text,
                None,
                line,
            )?;
        }
    }
    let mut summary = data.language.clone().unwrap_or_default();
    if data.language.is_some() {
        summary.push_str("  ");
    }
    summary.push_str(&format!(
        "{}: {}  {}: {}  {}: {}",
        options.locale.pick("Stars", "星标", "スター"),
        data.stars,
        options.locale.pick("Forks", "Fork", "フォーク"),
        data.forks,
        options.locale.pick("Issues", "议题", "イシュー"),
        data.open_issues,
    ));
    let text_x = CARD_PADDING + u32::from(options.show_icons) * ICON_COLUMN_WIDTH;
    if options.show_icons {
        document.tag(
            "circle",
            &[
                attr("cx", CARD_PADDING + 4),
                attr("cy", 110),
                attr("r", 4),
                attr("fill", palette.icon.to_hex()),
            ],
            true,
        )?;
    }
    push_text(
        &mut document,
        text_x,
        114,
        BODY_FONT_SIZE,
        palette.text,
        None,
        &truncate_to_width(&summary, content_width, BODY_FONT_SIZE),
    )?;
    document.finish()
}
