pub const CARD_WIDTH: u32 = 450;
pub const STATS_HEIGHT: u32 = 195;
pub const LANGUAGES_HEIGHT: u32 = 195;
pub const REPO_HEIGHT: u32 = 120;
pub const GIST_BASE_HEIGHT: u32 = 80;
pub const GIST_ITEM_HEIGHT: u32 = 52;
pub const MIN_CARD_HEIGHT: u32 = GIST_BASE_HEIGHT;
pub const MAX_CARD_HEIGHT: u32 = 1000;
pub const DEFAULT_LINE_HEIGHT: u8 = 25;
pub const DEFAULT_DESCRIPTION_LINES: u8 = 2;
pub const DEFAULT_COUNT: u8 = 5;
pub const DEFAULT_TIMEOUT_SECS: u64 = 20;
pub const DEFAULT_TOKEN_ENV: &str = "GITHUB_TOKEN";
pub const DEFAULT_THEME: &str = "default";
macro_rules! record {
    ($($derive:ident),+; $name:ident { $($field:ident: $ty:ty),+ $(,)? }) => {
        #[derive($($derive),+)] pub struct $name { $(pub $field: $ty),+ }
    };
}
macro_rules! const_methods {
    (color $($name:ident),+) => { $(pub const fn $name(r: u8, g: u8, b: u8) -> Self { Self { r, g, b } })+ };
    (u32 $($name:ident),+) => { $(pub const fn $name(&self) -> u32 { self.$name })+ };
}
macro_rules! named_enum {
    ($name:ident { $first:ident => $first_text:literal $(, $rest:ident => $rest_text:literal)* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)] pub enum $name { #[default] $first, $($rest,)* }
        impl $name {
            pub fn parse(value: &str) -> Option<Self> {
                named(value, &[($first_text, Self::$first) $(, ($rest_text, Self::$rest))*])
            }
        }
    };
}
macro_rules! card_data {
    ($($variant:ident($data:ident) => $kind:ident),+ $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq)] pub enum CardData { $($variant($data)),+ }
        impl CardData {
            pub fn kind(&self) -> CardKind {
                match self { $(Self::$variant(_) => CardKind::$kind),+ }
            }
        }
    };
}
record!(Debug, Clone, Copy, PartialEq, Eq, Hash; Color { r: u8, g: u8, b: u8 });
#[rustfmt::skip]
impl Color {
    const_methods!(color from_rgb, new);
    pub fn parse(value: &str) -> Option<Self> { let digits = value.strip_prefix('#').filter(|d| d.len() == 6 && !d.starts_with('+'))?; let n = u32::from_str_radix(digits, 16).ok()?; Some(Self { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8 }) }
    pub fn to_hex(self) -> String { format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b) }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Background {
    Transparent,
    Color(Color),
}
#[rustfmt::skip]
impl Background {
    pub fn parse(value: &str) -> Option<Self> { (value == "transparent").then_some(Self::Transparent).or_else(|| Color::parse(value).map(Self::Color)) }
    pub const fn is_transparent(self) -> bool { matches!(self, Self::Transparent) }
}
record!(Debug, Clone, Copy, PartialEq, Eq, Default; CardDimensions { width: u32, height: u32 });
impl CardDimensions {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
    const_methods!(u32 width, height);
}
record!(Debug, Clone, Copy, PartialEq, Eq, Default; ColorOverrides { background: Option<Background>, border: Option<Color>, title: Option<Color>, text: Option<Color>, icon: Option<Color> });
record!(Debug, Clone, Copy, PartialEq, Eq; ThemePalette { background: Background, border: Color, title: Color, text: Color, icon: Color, accent: Color });
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardKind {
    Stats,
    Languages,
    Repo,
    Gist,
}
#[rustfmt::skip]
impl CardKind {
    pub const fn exclude_fork_default(self) -> bool { matches!(self, Self::Languages) }
}
named_enum!(Locale { En => "en", ZhCn => "zh-CN", Ja => "ja" });
#[rustfmt::skip]
impl Locale {
    pub fn pick<'a>(&self, en: &'a str, zh_cn: &'a str, ja: &'a str) -> &'a str { [en, zh_cn, ja][*self as usize] }
}
named_enum!(Layout { Default => "default", Compact => "compact" });
named_enum!(RankIcon { Default => "default", Github => "github", GithubDark => "github_dark", Percentile => "percentile" });
#[rustfmt::skip]
fn named<T: Copy>(value: &str, entries: &[(&str, T)]) -> Option<T> { entries.iter().find(|(name, _)| *name == value).map(|(_, item)| *item) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    User(String),
    Repository { owner: String, repo: String },
}
record!(Debug, Clone, Copy, PartialEq, Eq, Default; StatsHidden { repositories: bool, followers: bool, following: bool, stars: bool, forks: bool, contributions: bool });
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ContributionYears([u16; 4]);
#[rustfmt::skip]
impl ContributionYears {
    pub fn from_current(current_year: u16) -> Self { Self(std::array::from_fn(|index| current_year.saturating_sub(index as u16))) }
    pub const fn years(&self) -> &[u16; 4] { &self.0 }
}
record!(Debug, Clone, PartialEq, Eq, Default; StatsData { login: String, public_repos: u64, followers: u64, following: u64, total_stars: u64, total_forks: u64, contribution_years: ContributionYears });
record!(Debug, Clone, PartialEq, Eq, Default; LanguageShare { name: String, bytes: u64, percent_tenths: u16 });
record!(Debug, Clone, PartialEq, Eq, Default; LanguagesData { total_bytes: u64, languages: Vec<LanguageShare> });
record!(Debug, Clone, PartialEq, Eq, Default; RepoData { owner: String, name: String, description: Option<String>, language: Option<String>, stars: u64, forks: u64, open_issues: u64 });
record!(Debug, Clone, PartialEq, Eq, Default; GistItem { name: String, description: Option<String>, language: Option<String> });
record!(Debug, Clone, PartialEq, Eq, Default; GistData { items: Vec<GistItem> });
card_data!(Stats(StatsData) => Stats, Languages(LanguagesData) => Languages, Repo(RepoData) => Repo, Gist(GistData) => Gist);
#[rustfmt::skip]
record!(Debug, Clone, PartialEq, Eq; CommandOptions { kind: CardKind, target: Target, output: std::path::PathBuf, token_env: String, theme: String, title: Option<String>, hide_title: bool, locale: Locale, layout: Layout, hide_rank: bool, rank_icon: RankIcon, count: Option<u8>, exclude_fork: bool, hide_progress: bool, show_owner: bool, show_icons: bool, line_height: u8, description_lines_count: u8, exclude_repos: Vec<String>, hidden_stats: StatsHidden, hidden_languages: Vec<String>, colors: ColorOverrides, force: bool, timeout: std::time::Duration });
#[rustfmt::skip]
impl CommandOptions {
    pub fn effective_count(&self) -> Option<u8> { matches!(self.kind, CardKind::Languages | CardKind::Gist).then_some(self.count.unwrap_or(5)) }
    pub fn display_title(&self) -> Option<String> { let d = ["GitHub Stats", "Most Used Languages", "Repository", "Gists"]; (!self.hide_title).then(|| self.title.as_deref().unwrap_or(d[self.kind as usize]).to_owned()) }
    pub fn palette(&self, mut palette: ThemePalette) -> ThemePalette { palette.background = self.colors.background.unwrap_or(palette.background); palette.border = self.colors.border.unwrap_or(palette.border); palette.title = self.colors.title.unwrap_or(palette.title); palette.text = self.colors.text.unwrap_or(palette.text); palette.icon = self.colors.icon.unwrap_or(palette.icon); palette }
}
#[rustfmt::skip]
pub fn rounded_percent_tenths(bytes: u64, total: u64) -> u16 { let (b, t) = (u128::from(bytes), u128::from(total)); u16::try_from((b * 1000 * (t != 0) as u128 + t / 2) / t.max(1)).unwrap_or(u16::MAX) }
