use crate::error::Result;
use crate::svg::common::{
    BODY_FONT_SIZE, CARD_PADDING, ICON_COLUMN_WIDTH, SMALL_FONT_SIZE, SvgDocument, attr,
    push_card_frame, push_card_title, push_text, truncate_to_width,
};
use crate::types::{
    CARD_WIDTH, CardDimensions, CommandOptions, Layout, RankIcon, STATS_HEIGHT, StatsData,
    ThemePalette,
};
pub fn render_stats(
    data: &StatsData,
    options: &CommandOptions,
    palette: ThemePalette,
) -> Result<String> {
    let pal = options.palette(palette);
    let dimensions = CardDimensions {
        width: CARD_WIDTH,
        height: STATS_HEIGHT,
    };
    let mut document = SvgDocument::new(dimensions)?;
    push_card_frame(&mut document, dimensions, pal)?;
    push_card_title(&mut document, options, dimensions.width, pal)?;
    let login = truncate_to_width(&data.login, 220, BODY_FONT_SIZE);
    push_body(&mut document, CARD_PADDING, 58, pal, &login)?;
    let line_height = u32::from(options.line_height.max(20));
    let y1: u32 = 88;
    let y2 = y1.saturating_add(line_height);
    let y3 = y2.saturating_add(line_height);
    let icons = options.show_icons;
    let positions = [
        (CARD_PADDING, y1),
        (CARD_PADDING, y2),
        (CARD_PADDING, y3),
        (245, y1),
        (245, y2),
    ];
    let labels = [
        options.locale.pick("Repositories", "仓库", "リポジトリ"),
        options.locale.pick("Followers", "关注者", "フォロワー"),
        options.locale.pick("Following", "关注", "フォロー中"),
        options.locale.pick("Stars", "星标", "スター"),
        options.locale.pick("Forks", "Fork", "フォーク"),
    ];
    let rows = [
        (data.public_repos, options.hidden_stats.repositories),
        (data.followers, options.hidden_stats.followers),
        (data.following, options.hidden_stats.following),
        (data.total_stars, options.hidden_stats.stars),
        (data.total_forks, options.hidden_stats.forks),
    ];
    for (index, (value, hidden)) in rows.into_iter().enumerate() {
        if hidden {
            continue;
        }
        let (x, y) = positions[index];
        stat_row(&mut document, x, y, labels[index], value, icons, pal)?;
    }
    if !options.hidden_stats.contributions {
        let cy = y3.min(178);
        let label = options.locale.pick(
            "Contributions: Public activity unavailable",
            "贡献：公共活动数据不可用",
            "コントリビューション: 公開アクティビティは利用できません",
        );
        let label = truncate_to_width(label, 400, SMALL_FONT_SIZE);
        let text_x = CARD_PADDING + if icons { ICON_COLUMN_WIDTH } else { 0 };
        if icons {
            push_icon(&mut document, CARD_PADDING, cy, pal)?;
        }
        push_small(&mut document, text_x, cy, pal, &label)?;
        let years = data.contribution_years.years();
        let years_text = years
            .iter()
            .map(|year| year.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let years_y = cy.saturating_add(12).min(190);
        push_small(&mut document, CARD_PADDING, years_y, pal, &years_text)?;
    }
    if !options.hide_rank {
        let (grade, percentile) = rank_for(data);
        let text = match options.rank_icon {
            RankIcon::Percentile => format!("Top {percentile}%"),
            _ => format!("Rank: {grade}"),
        };
        let (x, y) = match options.layout {
            Layout::Compact => (425, 28),
            Layout::Default => (425, 190),
        };
        push_text(
            &mut document,
            x,
            y,
            SMALL_FONT_SIZE,
            pal.accent,
            Some("end"),
            &text,
        )?;
    }
    document.finish()
}
fn push_icon(document: &mut SvgDocument, x: u32, y: u32, palette: ThemePalette) -> Result<()> {
    let attrs = [
        attr("cx", x + 4),
        attr("cy", y.saturating_sub(4)),
        attr("r", 4),
        attr("fill", palette.icon.to_hex()),
    ];
    document.tag("circle", &attrs, true)
}
fn push_body(
    document: &mut SvgDocument,
    x: u32,
    y: u32,
    palette: ThemePalette,
    text: &str,
) -> Result<()> {
    push_text(document, x, y, BODY_FONT_SIZE, palette.text, None, text)
}
fn push_small(
    document: &mut SvgDocument,
    x: u32,
    y: u32,
    palette: ThemePalette,
    text: &str,
) -> Result<()> {
    push_text(document, x, y, SMALL_FONT_SIZE, palette.text, None, text)
}
fn stat_row(
    document: &mut SvgDocument,
    x: u32,
    y: u32,
    label: &str,
    value: u64,
    show_icon: bool,
    palette: ThemePalette,
) -> Result<()> {
    if show_icon {
        push_icon(document, x, y, palette)?;
    }
    let text = truncate_to_width(&format!("{label}: {value}"), 190, BODY_FONT_SIZE);
    let text_x = x + if show_icon { ICON_COLUMN_WIDTH } else { 0 };
    push_body(document, text_x, y, palette, &text)
}
fn rank_for(data: &StatsData) -> (&'static str, u32) {
    let score = data
        .total_stars
        .saturating_add(data.followers.saturating_mul(4))
        .saturating_add(data.public_repos.saturating_mul(10));
    match score {
        20_001..=u64::MAX => ("A+", 1),
        10_001..=20_000 => ("A", 5),
        5_001..=10_000 => ("B+", 10),
        2_001..=5_000 => ("B", 25),
        501..=2_000 => ("C+", 50),
        _ => ("C", 75),
    }
}
