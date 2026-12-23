pub mod common;
pub mod gist;
pub mod languages;
pub mod repo;
pub mod stats;
use crate::error::{Error, Result};
use crate::themes::find_theme;
use crate::types::{CardData, CommandOptions};
pub fn render_card(data: &CardData, options: &CommandOptions) -> Result<String> {
    if data.kind() != options.kind {
        return Err(Error::svg(
            "card data does not match the selected card kind",
        ));
    }
    let theme = find_theme(&options.theme).ok_or_else(|| Error::args("unknown theme"))?;
    let palette = theme.palette;
    match data {
        CardData::Stats(data) => stats::render_stats(data, options, palette),
        CardData::Languages(data) => languages::render_languages(data, options, palette),
        CardData::Repo(data) => repo::render_repo(data, options, palette),
        CardData::Gist(data) => gist::render(data, options, palette),
    }
}
