use crate::types::{Background, Color, ColorOverrides, ThemePalette};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub palette: ThemePalette,
}
pub const DEFAULT_BORDER: Color = Color::new(0xE4, 0xE2, 0xE2);
#[rustfmt::skip]
const fn h(value: u32) -> Color { Color::new((value >> 16) as u8, (value >> 8) as u8, value as u8) }
#[rustfmt::skip]
const fn t(n: &'static str, b: u32, ti: u32, tx: u32, ic: u32) -> Theme { let background = if b == u32::MAX { Background::Transparent } else { Background::Color(h(b)) }; let title = h(ti); Theme { name: n, palette: ThemePalette { background, border: DEFAULT_BORDER, title, text: h(tx), icon: h(ic), accent: title } } }
macro_rules! themes {
    ($(($n:literal, $b:expr, $ti:expr, $tx:expr, $ic:expr)),* $(,)?) => {
        pub const THEMES: &[Theme] = &[$(t($n, $b, $ti, $tx, $ic)),*];
        pub const THEME_COUNT: usize = THEMES.len();
        pub const THEME_NAMES: [&str; THEME_COUNT] = [$($n),*];
    };
}
#[rustfmt::skip]
themes! {
    ("default", 0xFFFEFE, 0x2F80ED, 0x434D58, 0x4C71F2), ("default_repocard", 0xFFFEFE, 0x2F80ED, 0x586069, 0x4C71F2), ("transparent", u32::MAX, 0x006AFF, 0x417E87, 0x0579C3), ("radical", 0x141321, 0xFE428E, 0xA9FEF7, 0xF8D847), ("merko", 0x0A0F0B, 0xABD200, 0x68B587, 0xB7D364), ("gruvbox", 0x282828, 0xFABD2F, 0x8EC07C, 0xFE8019), ("tokyonight", 0x1A1B27, 0x70A5FD, 0x38BDAE, 0xBF91F3), ("onedark", 0x282C34, 0xE4BF7A, 0xDF6D74, 0x8EB573),
    ("cobalt", 0x193549, 0xE683D9, 0x75EEB2, 0x0480EF), ("synthwave", 0x2B213A, 0xE2E9EC, 0xE5289E, 0xE5289E), ("highcontrast", 0x000000, 0xE7F216, 0xFFFFFF, 0x00FFFF), ("dracula", 0x282A36, 0xFF6E96, 0xF8F8F2, 0x79DAFA), ("prussian", 0x172F45, 0x33D6FF, 0x6F9BCE, 0x00B1FF), ("monokai", 0x272822, 0xEB1F6A, 0xF1F1EB, 0xE28905), ("vue", 0xFFFEFE, 0x41B883, 0x6C757D, 0x41B883), ("vue-dark", 0x273849, 0x41B883, 0xFFFEFE, 0x41B883),
    ("shades-of-purple", 0x2D2B55, 0xFAD000, 0xA599E9, 0xB362FF), ("nightowl", 0x011627, 0xC792EA, 0x7FDBCA, 0xFFEB95), ("buefy", 0xFFFFFF, 0x7957D5, 0x363636, 0xFF3860), ("blue-green", 0x040F0F, 0x00E7A5, 0xFFFFFF, 0x00E7A5), ("algolia", 0x050F2C, 0x00AEFF, 0xFFFFFF, 0x2DDE98), ("great-gatsby", 0x000000, 0xFFA726, 0xD3C7A1, 0xFFB74D), ("darcula", 0x242424, 0xBA5F17, 0xBEBEBE, 0x84628F), ("bear", 0x1F1F1F, 0xE03C8A, 0xBEBEBE, 0x00B4A0),
    ("solarized-dark", 0x002B36, 0x268BD2, 0x859900, 0xB58900), ("solarized-light", 0xFDF6E3, 0x268BD2, 0x859900, 0xB58900), ("chartreuse-dark", 0x000000, 0x7FFF00, 0xFFFFFF, 0x00BFFF), ("nord", 0x2E3440, 0x81A1C1, 0xD8DEE9, 0x88C0D0), ("gotham", 0x0C1014, 0x2AA889, 0x99D1CE, 0x599CAB), ("material-palenight", 0x292D3E, 0xC792EA, 0xA6ACCD, 0x89DDFF), ("graywhite", 0xFFFFFF, 0x24292E, 0x24292E, 0x24292E), ("vision-friendly-dark", 0x000000, 0xFFB000, 0xFFFFFF, 0xFFB000),
    ("ayu-mirage", 0x1F2430, 0xFFCC66, 0xD9D8D8, 0x73D0FF), ("midnight-purple", 0x000000, 0x9745F5, 0xFFFFFF, 0x9F4BFF), ("calm", 0x2C2F33, 0xE07A5F, 0xC5C5C5, 0x9D7B6F), ("flag-india", 0x138808, 0xFF9933, 0xFFFFFF, 0xFF9933), ("omni", 0x282A36, 0xFF79C6, 0xF8F8F2, 0xBD93F9), ("react", 0x20232A, 0x61DAFB, 0xFFFFFF, 0x61DAFB), ("jolly", 0x2E3235, 0xFFC0CB, 0xFFFFFF, 0xFFC0CB), ("maroongold", 0x2B1A1A, 0xF9D649, 0xE0E0E0, 0xF08E7F),
    ("yeblu", 0x002046, 0xFFFF00, 0xFFFFFF, 0xFFFF00), ("blueberry", 0x1F273F, 0x82AAFF, 0xFFFFFF, 0x82AAFF), ("slateorange", 0x36393F, 0xFAA627, 0xFFFFFF, 0xFAA627), ("kacho_ga", 0x2B1A1A, 0xBF4A3F, 0xFFFFFF, 0xA64841), ("outrun", 0x141321, 0xFF007F, 0xFFFFFF, 0xFF007F), ("ocean_dark", 0x0F172A, 0x8957E5, 0xFFFFFF, 0x8957E5), ("city_lights", 0x1F2937, 0xF2C4FA, 0xFFFFFF, 0xF2C4FA), ("github_dark", 0x0D1117, 0x58A6FF, 0xC9D1D9, 0x79C0FF),
    ("discord_old_blurple", 0x2C2F33, 0x7289DA, 0xFFFFFF, 0x7289DA), ("aura_dark", 0x1C1B22, 0xA277FF, 0xEDECEE, 0xA277FF), ("panda", 0x1F1F1F, 0xF9F9F9, 0xF9F9F9, 0xFF6E6E), ("noctis_minimus", 0x1A1D24, 0xA5B4FC, 0xFFFFFF, 0xA5B4FC), ("swift", 0x1C1C1E, 0xF5A623, 0xFFFFFF, 0xF5A623), ("aura", 0x15141B, 0xA277FF, 0xEDECEE, 0xA277FF), ("apprentice", 0x262626, 0xBC8C5B, 0xA6A6A6, 0xBC8C5B), ("moltack", 0x1A1A1A, 0xFFDB6D, 0xD8D8D8, 0xFFDB6D),
    ("codeSTACKr", 0x000000, 0xFF0000, 0xFFFFFF, 0xFF0000), ("rose", 0x1A1A1A, 0xF8A3C1, 0xFFFFFF, 0xF8A3C1), ("catppuccin_mocha", 0x1E1E2E, 0x89B4FA, 0xCDD6F4, 0x89B4FA), ("date_night", 0x1A1A1A, 0xFF9800, 0xFFFFFF, 0xFF9800), ("one_dark_pro", 0x282C34, 0x61AFEF, 0xABB2BF, 0x61AFEF), ("rose_pine", 0x191724, 0xEBBCBA, 0xE0DEF4, 0xEBBCBA), ("holi", 0x1A1A1A, 0xFF9E64, 0xFFFFFF, 0xFF9E64)
}
#[rustfmt::skip]
pub fn all_themes() -> &'static [Theme] { THEMES }
#[rustfmt::skip]
pub fn find_theme(name: &str) -> Option<&'static Theme> { THEMES.iter().find(|theme| theme.name.eq_ignore_ascii_case(name)) }
#[rustfmt::skip]
pub fn theme_names() -> impl Iterator<Item = &'static str> { THEMES.iter().map(|theme| theme.name) }
#[rustfmt::skip]
pub fn is_known_theme(name: &str) -> bool { find_theme(name).is_some() }
#[rustfmt::skip]
pub fn default_theme() -> &'static Theme { &THEMES[0] }
#[rustfmt::skip]
pub fn with_background(theme: &Theme, background: Background) -> Theme { Theme { name: theme.name, palette: ThemePalette { background, ..theme.palette } } }
#[rustfmt::skip]
pub fn apply_overrides(theme: &Theme, overrides: ColorOverrides) -> Theme { let palette = theme.palette; Theme { name: theme.name, palette: ThemePalette { background: overrides.background.unwrap_or(palette.background), border: overrides.border.unwrap_or(palette.border), title: overrides.title.unwrap_or(palette.title), text: overrides.text.unwrap_or(palette.text), icon: overrides.icon.unwrap_or(palette.icon), accent: palette.accent } } }
#[rustfmt::skip]
pub fn resolve_theme(name: &str, overrides: ColorOverrides) -> Option<Theme> { find_theme(name).map(|theme| apply_overrides(theme, overrides)) }
