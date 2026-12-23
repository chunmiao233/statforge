use crate::themes;
use crate::types::{Background, Color, ColorOverrides};

const fn col(r: u8, g: u8, b: u8) -> Color {
    Color::new(r, g, b)
}

const fn bg(r: u8, g: u8, b: u8) -> Background {
    Background::Color(col(r, g, b))
}

const BORDER: Color = col(0xE4, 0xE2, 0xE2);

struct ExpectedTheme {
    name: &'static str,
    background: Background,
    title: Color,
    text: Color,
    icon: Color,
}

const EXPECTED: [ExpectedTheme; 63] = [
    ExpectedTheme {
        name: "default",
        background: bg(255, 254, 254),
        title: col(47, 128, 237),
        text: col(67, 77, 88),
        icon: col(76, 113, 242),
    },
    ExpectedTheme {
        name: "default_repocard",
        background: bg(255, 254, 254),
        title: col(47, 128, 237),
        text: col(88, 96, 105),
        icon: col(76, 113, 242),
    },
    ExpectedTheme {
        name: "transparent",
        background: Background::Transparent,
        title: col(0, 106, 255),
        text: col(65, 126, 135),
        icon: col(5, 121, 195),
    },
    ExpectedTheme {
        name: "radical",
        background: bg(20, 19, 33),
        title: col(254, 66, 142),
        text: col(169, 254, 247),
        icon: col(248, 216, 71),
    },
    ExpectedTheme {
        name: "merko",
        background: bg(10, 15, 11),
        title: col(171, 210, 0),
        text: col(104, 181, 135),
        icon: col(183, 211, 100),
    },
    ExpectedTheme {
        name: "gruvbox",
        background: bg(40, 40, 40),
        title: col(250, 189, 47),
        text: col(142, 192, 124),
        icon: col(254, 128, 25),
    },
    ExpectedTheme {
        name: "tokyonight",
        background: bg(26, 27, 39),
        title: col(112, 165, 253),
        text: col(56, 189, 174),
        icon: col(191, 145, 243),
    },
    ExpectedTheme {
        name: "onedark",
        background: bg(40, 44, 52),
        title: col(228, 191, 122),
        text: col(223, 109, 116),
        icon: col(142, 181, 115),
    },
    ExpectedTheme {
        name: "cobalt",
        background: bg(25, 53, 73),
        title: col(230, 131, 217),
        text: col(117, 238, 178),
        icon: col(4, 128, 239),
    },
    ExpectedTheme {
        name: "synthwave",
        background: bg(43, 33, 58),
        title: col(226, 233, 236),
        text: col(229, 40, 158),
        icon: col(229, 40, 158),
    },
    ExpectedTheme {
        name: "highcontrast",
        background: bg(0, 0, 0),
        title: col(231, 242, 22),
        text: col(255, 255, 255),
        icon: col(0, 255, 255),
    },
    ExpectedTheme {
        name: "dracula",
        background: bg(40, 42, 54),
        title: col(255, 110, 150),
        text: col(248, 248, 242),
        icon: col(121, 218, 250),
    },
    ExpectedTheme {
        name: "prussian",
        background: bg(23, 47, 69),
        title: col(51, 214, 255),
        text: col(111, 155, 206),
        icon: col(0, 177, 255),
    },
    ExpectedTheme {
        name: "monokai",
        background: bg(39, 40, 34),
        title: col(235, 31, 106),
        text: col(241, 241, 235),
        icon: col(226, 137, 5),
    },
    ExpectedTheme {
        name: "vue",
        background: bg(255, 254, 254),
        title: col(65, 184, 131),
        text: col(108, 117, 125),
        icon: col(65, 184, 131),
    },
    ExpectedTheme {
        name: "vue-dark",
        background: bg(39, 56, 73),
        title: col(65, 184, 131),
        text: col(255, 254, 254),
        icon: col(65, 184, 131),
    },
    ExpectedTheme {
        name: "shades-of-purple",
        background: bg(45, 43, 85),
        title: col(250, 208, 0),
        text: col(165, 153, 233),
        icon: col(179, 98, 255),
    },
    ExpectedTheme {
        name: "nightowl",
        background: bg(1, 22, 39),
        title: col(199, 146, 234),
        text: col(127, 219, 202),
        icon: col(255, 235, 149),
    },
    ExpectedTheme {
        name: "buefy",
        background: bg(255, 255, 255),
        title: col(121, 87, 213),
        text: col(54, 54, 54),
        icon: col(255, 56, 96),
    },
    ExpectedTheme {
        name: "blue-green",
        background: bg(4, 15, 15),
        title: col(0, 231, 165),
        text: col(255, 255, 255),
        icon: col(0, 231, 165),
    },
    ExpectedTheme {
        name: "algolia",
        background: bg(5, 15, 44),
        title: col(0, 174, 255),
        text: col(255, 255, 255),
        icon: col(45, 222, 152),
    },
    ExpectedTheme {
        name: "great-gatsby",
        background: bg(0, 0, 0),
        title: col(255, 167, 38),
        text: col(211, 199, 161),
        icon: col(255, 183, 77),
    },
    ExpectedTheme {
        name: "darcula",
        background: bg(36, 36, 36),
        title: col(186, 95, 23),
        text: col(190, 190, 190),
        icon: col(132, 98, 143),
    },
    ExpectedTheme {
        name: "bear",
        background: bg(31, 31, 31),
        title: col(224, 60, 138),
        text: col(190, 190, 190),
        icon: col(0, 180, 160),
    },
    ExpectedTheme {
        name: "solarized-dark",
        background: bg(0, 43, 54),
        title: col(38, 139, 210),
        text: col(133, 153, 0),
        icon: col(181, 137, 0),
    },
    ExpectedTheme {
        name: "solarized-light",
        background: bg(253, 246, 227),
        title: col(38, 139, 210),
        text: col(133, 153, 0),
        icon: col(181, 137, 0),
    },
    ExpectedTheme {
        name: "chartreuse-dark",
        background: bg(0, 0, 0),
        title: col(127, 255, 0),
        text: col(255, 255, 255),
        icon: col(0, 191, 255),
    },
    ExpectedTheme {
        name: "nord",
        background: bg(46, 52, 64),
        title: col(129, 161, 193),
        text: col(216, 222, 233),
        icon: col(136, 192, 208),
    },
    ExpectedTheme {
        name: "gotham",
        background: bg(12, 16, 20),
        title: col(42, 168, 137),
        text: col(153, 209, 206),
        icon: col(89, 156, 171),
    },
    ExpectedTheme {
        name: "material-palenight",
        background: bg(41, 45, 62),
        title: col(199, 146, 234),
        text: col(166, 172, 205),
        icon: col(137, 221, 255),
    },
    ExpectedTheme {
        name: "graywhite",
        background: bg(255, 255, 255),
        title: col(36, 41, 46),
        text: col(36, 41, 46),
        icon: col(36, 41, 46),
    },
    ExpectedTheme {
        name: "vision-friendly-dark",
        background: bg(0, 0, 0),
        title: col(255, 176, 0),
        text: col(255, 255, 255),
        icon: col(255, 176, 0),
    },
    ExpectedTheme {
        name: "ayu-mirage",
        background: bg(31, 36, 48),
        title: col(255, 204, 102),
        text: col(217, 216, 216),
        icon: col(115, 208, 255),
    },
    ExpectedTheme {
        name: "midnight-purple",
        background: bg(0, 0, 0),
        title: col(151, 69, 245),
        text: col(255, 255, 255),
        icon: col(159, 75, 255),
    },
    ExpectedTheme {
        name: "calm",
        background: bg(44, 47, 51),
        title: col(224, 122, 95),
        text: col(197, 197, 197),
        icon: col(157, 123, 111),
    },
    ExpectedTheme {
        name: "flag-india",
        background: bg(19, 136, 8),
        title: col(255, 153, 51),
        text: col(255, 255, 255),
        icon: col(255, 153, 51),
    },
    ExpectedTheme {
        name: "omni",
        background: bg(40, 42, 54),
        title: col(255, 121, 198),
        text: col(248, 248, 242),
        icon: col(189, 147, 249),
    },
    ExpectedTheme {
        name: "react",
        background: bg(32, 35, 42),
        title: col(97, 218, 251),
        text: col(255, 255, 255),
        icon: col(97, 218, 251),
    },
    ExpectedTheme {
        name: "jolly",
        background: bg(46, 50, 53),
        title: col(255, 192, 203),
        text: col(255, 255, 255),
        icon: col(255, 192, 203),
    },
    ExpectedTheme {
        name: "maroongold",
        background: bg(43, 26, 26),
        title: col(249, 214, 73),
        text: col(224, 224, 224),
        icon: col(240, 142, 127),
    },
    ExpectedTheme {
        name: "yeblu",
        background: bg(0, 32, 70),
        title: col(255, 255, 0),
        text: col(255, 255, 255),
        icon: col(255, 255, 0),
    },
    ExpectedTheme {
        name: "blueberry",
        background: bg(31, 39, 63),
        title: col(130, 170, 255),
        text: col(255, 255, 255),
        icon: col(130, 170, 255),
    },
    ExpectedTheme {
        name: "slateorange",
        background: bg(54, 57, 63),
        title: col(250, 166, 39),
        text: col(255, 255, 255),
        icon: col(250, 166, 39),
    },
    ExpectedTheme {
        name: "kacho_ga",
        background: bg(43, 26, 26),
        title: col(191, 74, 63),
        text: col(255, 255, 255),
        icon: col(166, 72, 65),
    },
    ExpectedTheme {
        name: "outrun",
        background: bg(20, 19, 33),
        title: col(255, 0, 127),
        text: col(255, 255, 255),
        icon: col(255, 0, 127),
    },
    ExpectedTheme {
        name: "ocean_dark",
        background: bg(15, 23, 42),
        title: col(137, 87, 229),
        text: col(255, 255, 255),
        icon: col(137, 87, 229),
    },
    ExpectedTheme {
        name: "city_lights",
        background: bg(31, 41, 55),
        title: col(242, 196, 250),
        text: col(255, 255, 255),
        icon: col(242, 196, 250),
    },
    ExpectedTheme {
        name: "github_dark",
        background: bg(13, 17, 23),
        title: col(88, 166, 255),
        text: col(201, 209, 217),
        icon: col(121, 192, 255),
    },
    ExpectedTheme {
        name: "discord_old_blurple",
        background: bg(44, 47, 51),
        title: col(114, 137, 218),
        text: col(255, 255, 255),
        icon: col(114, 137, 218),
    },
    ExpectedTheme {
        name: "aura_dark",
        background: bg(28, 27, 34),
        title: col(162, 119, 255),
        text: col(237, 236, 238),
        icon: col(162, 119, 255),
    },
    ExpectedTheme {
        name: "panda",
        background: bg(31, 31, 31),
        title: col(249, 249, 249),
        text: col(249, 249, 249),
        icon: col(255, 110, 110),
    },
    ExpectedTheme {
        name: "noctis_minimus",
        background: bg(26, 29, 36),
        title: col(165, 180, 252),
        text: col(255, 255, 255),
        icon: col(165, 180, 252),
    },
    ExpectedTheme {
        name: "swift",
        background: bg(28, 28, 30),
        title: col(245, 166, 35),
        text: col(255, 255, 255),
        icon: col(245, 166, 35),
    },
    ExpectedTheme {
        name: "aura",
        background: bg(21, 20, 27),
        title: col(162, 119, 255),
        text: col(237, 236, 238),
        icon: col(162, 119, 255),
    },
    ExpectedTheme {
        name: "apprentice",
        background: bg(38, 38, 38),
        title: col(188, 140, 91),
        text: col(166, 166, 166),
        icon: col(188, 140, 91),
    },
    ExpectedTheme {
        name: "moltack",
        background: bg(26, 26, 26),
        title: col(255, 219, 109),
        text: col(216, 216, 216),
        icon: col(255, 219, 109),
    },
    ExpectedTheme {
        name: "codeSTACKr",
        background: bg(0, 0, 0),
        title: col(255, 0, 0),
        text: col(255, 255, 255),
        icon: col(255, 0, 0),
    },
    ExpectedTheme {
        name: "rose",
        background: bg(26, 26, 26),
        title: col(248, 163, 193),
        text: col(255, 255, 255),
        icon: col(248, 163, 193),
    },
    ExpectedTheme {
        name: "catppuccin_mocha",
        background: bg(30, 30, 46),
        title: col(137, 180, 250),
        text: col(205, 214, 244),
        icon: col(137, 180, 250),
    },
    ExpectedTheme {
        name: "date_night",
        background: bg(26, 26, 26),
        title: col(255, 152, 0),
        text: col(255, 255, 255),
        icon: col(255, 152, 0),
    },
    ExpectedTheme {
        name: "one_dark_pro",
        background: bg(40, 44, 52),
        title: col(97, 175, 239),
        text: col(171, 178, 191),
        icon: col(97, 175, 239),
    },
    ExpectedTheme {
        name: "rose_pine",
        background: bg(25, 23, 36),
        title: col(235, 188, 186),
        text: col(224, 222, 244),
        icon: col(235, 188, 186),
    },
    ExpectedTheme {
        name: "holi",
        background: bg(26, 26, 26),
        title: col(255, 158, 100),
        text: col(255, 255, 255),
        icon: col(255, 158, 100),
    },
];

fn assert_background(actual: Background, expected: Background) {
    match (actual, expected) {
        (Background::Transparent, Background::Transparent) => {}
        (Background::Color(actual), Background::Color(expected)) => {
            assert!(actual == expected, "background color mismatch");
        }
        _ => panic!("background transparency mismatch"),
    }
}

#[test]
fn theme_names_match_expected_snapshot() {
    assert_eq!(themes::THEME_COUNT, 63);
    assert_eq!(themes::THEME_COUNT, themes::THEME_NAMES.len());
    assert_eq!(themes::THEME_NAMES.len(), EXPECTED.len());
    assert_eq!(themes::all_themes().len(), EXPECTED.len());

    for (actual, expected) in themes::THEME_NAMES.iter().zip(EXPECTED.iter()) {
        assert!(*actual == expected.name, "theme name mismatch");
    }
}

#[test]
fn theme_palettes_match_expected_snapshot() {
    assert!(themes::DEFAULT_BORDER == BORDER);
    assert_eq!(themes::THEMES.len(), EXPECTED.len());

    for (actual, expected) in themes::THEMES.iter().zip(EXPECTED.iter()) {
        assert!(actual.name == expected.name);
        assert_background(actual.palette.background, expected.background);
        assert!(actual.palette.border == BORDER);
        assert!(actual.palette.title == expected.title);
        assert!(actual.palette.text == expected.text);
        assert!(actual.palette.icon == expected.icon);
        assert!(actual.palette.accent == expected.title);
    }
}

#[test]
fn theme_lookup_is_ascii_case_insensitive_and_exact_otherwise() {
    for expected in EXPECTED.iter() {
        assert!(themes::is_known_theme(expected.name));
        let upper = expected.name.to_ascii_uppercase();
        assert!(themes::find_theme(&upper).is_some());
    }

    assert!(themes::find_theme("DrAcUlA").is_some());
    assert!(themes::find_theme("CODEstackR").is_some());
    assert!(themes::find_theme("").is_none());
    assert!(themes::find_theme(" default").is_none());
    assert!(themes::find_theme("default ").is_none());
    assert!(themes::find_theme("unknown").is_none());
}

#[test]
fn default_theme_is_default_variant() {
    let theme = themes::default_theme();
    assert!(theme.name == "default");
    assert!(themes::resolve_theme("default", ColorOverrides::default()).is_some());
}

#[test]
fn transparent_background_is_recognized_and_can_override_theme() {
    let transparent_theme = themes::find_theme("transparent").expect("transparent theme");
    assert!(matches!(
        transparent_theme.palette.background,
        Background::Transparent
    ));

    let resolved = themes::resolve_theme("transparent", ColorOverrides::default())
        .expect("resolved transparent theme");
    assert!(matches!(
        resolved.palette.background,
        Background::Transparent
    ));

    let default_theme = themes::default_theme();
    let transparent_override = themes::with_background(default_theme, Background::Transparent);
    assert!(matches!(
        transparent_override.palette.background,
        Background::Transparent
    ));
    assert!(transparent_override.name == default_theme.name);
}

#[test]
fn explicit_colors_override_theme_palette() {
    let custom_border = col(0x10, 0x20, 0x30);
    let custom_title = col(0x40, 0x50, 0x60);
    let custom_text = col(0x70, 0x80, 0x90);
    let custom_icon = col(0xA0, 0xB0, 0xC0);

    let base = themes::find_theme("dracula").expect("dracula theme");
    let overrides = ColorOverrides {
        border: Some(custom_border),
        title: Some(custom_title),
        text: Some(custom_text),
        icon: Some(custom_icon),
        ..ColorOverrides::default()
    };
    let themed = themes::resolve_theme("dracula", overrides).expect("dracula with overrides");

    assert!(themed.name == "dracula");
    assert!(themed.palette.border == custom_border);
    assert!(themed.palette.title == custom_title);
    assert!(themed.palette.text == custom_text);
    assert!(themed.palette.icon == custom_icon);
    assert_background(themed.palette.background, base.palette.background);
}

#[test]
fn unset_override_fields_keep_theme_values() {
    let custom_title = col(0x11, 0x22, 0x33);
    let base = themes::find_theme("nord").expect("nord theme");
    let overrides = ColorOverrides {
        title: Some(custom_title),
        ..ColorOverrides::default()
    };
    let themed = themes::apply_overrides(base, overrides);

    assert!(themed.palette.title == custom_title);
    assert!(themed.palette.border == base.palette.border);
    assert!(themed.palette.text == base.palette.text);
    assert!(themed.palette.icon == base.palette.icon);
    assert_background(themed.palette.background, base.palette.background);
}
