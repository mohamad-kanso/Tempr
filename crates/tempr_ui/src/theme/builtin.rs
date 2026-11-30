//! The two themes that ship with Tempr. They are ordinary `ThemeData`: the
//! same type a plugin registers, so nothing here is privileged except the
//! names, which a plugin theme may not reuse.

use tempr_domain::HighlightKind as K;
use tempr_plugin::theme::{Appearance, ThemeColors, ThemeData, ThemeFonts};

pub const DARK_NAME: &str = "tempr-dark";
pub const LIGHT_NAME: &str = "tempr-light";

/// The theme used when nothing else resolves (spec §12: never lock the user
/// out of a working UI).
pub const DEFAULT_NAME: &str = DARK_NAME;

fn fonts() -> ThemeFonts {
    ThemeFonts {
        ui_family: ".SystemUIFont".into(),
        ui_size: 14.0,
        mono_family: "monospace".into(),
        mono_size: 14.0,
    }
}

/// Fill a per-kind table from a closure, so the mapping stays one exhaustive
/// `match` (a new `HighlightKind` fails to compile here until it has a colour).
fn highlight(color: impl Fn(K) -> u32) -> [u32; K::COUNT] {
    K::ALL.map(color)
}

/// Catppuccin Mocha derived: the palette the app shipped with.
pub fn dark() -> ThemeData {
    const TEXT: u32 = 0xcdd6f4;
    ThemeData {
        name: DARK_NAME.into(),
        appearance: Appearance::Dark,
        colors: ThemeColors {
            surface: 0x1e1e2e,
            surface_raised: 0x181825,
            surface_input: 0x11111b,
            border: 0x313244,
            text: TEXT,
            text_dim: 0x6c7086,
            accent: 0x89b4fa,
            selection: 0x89b4fa,
            error: 0xf38ba8,
            warning: 0xf9e2af,
            success: 0xa6e3a1,
            gutter: 0x45475a,
            current_line: 0x24243a,
        },
        highlight: highlight(|kind| match kind {
            K::Keyword => 0x89b4fa,
            K::KeywordOperator => 0xcba6f7,
            K::String => 0xa6e3a1,
            K::Number | K::Boolean => 0xfab387,
            K::Comment => 0x6c7086,
            K::FunctionCall | K::Parameter => 0x89dceb,
            K::Type => 0xf9e2af,
            K::Operator => 0x94e2d5,
            K::Punctuation => 0x9399b2,
            K::Variable | K::Field | K::Other => TEXT,
        }),
        fonts: fonts(),
    }
}

/// Catppuccin Latte derived. Body text clears WCAG AA (4.5:1) on both
/// `surface` and `surface_raised`; the test in `theme::tests` enforces it.
pub fn light() -> ThemeData {
    const TEXT: u32 = 0x4c4f69;
    ThemeData {
        name: LIGHT_NAME.into(),
        appearance: Appearance::Light,
        colors: ThemeColors {
            surface: 0xeff1f5,
            surface_raised: 0xe6e9ef,
            surface_input: 0xffffff,
            border: 0xccd0da,
            text: TEXT,
            text_dim: 0x5c5f77,
            accent: 0x1e66f5,
            selection: 0x1e66f5,
            error: 0xd20f39,
            warning: 0xdf8e1d,
            success: 0x40a02b,
            gutter: 0x8c8fa1,
            current_line: 0xe6e9ef,
        },
        highlight: highlight(|kind| match kind {
            K::Keyword => 0x1e66f5,
            K::KeywordOperator => 0x8839ef,
            K::String => 0x2d7d1c,
            K::Number | K::Boolean => 0xc4510a,
            K::Comment => 0x7c7f93,
            K::FunctionCall | K::Parameter => 0x176f85,
            K::Type => 0x9a5f0c,
            K::Operator => 0x137a7f,
            K::Punctuation => 0x6c6f85,
            K::Variable | K::Field | K::Other => TEXT,
        }),
        fonts: fonts(),
    }
}

/// Every builtin, in name order (the order `theme::CycleTheme` walks).
pub fn all() -> Vec<ThemeData> {
    vec![dark(), light()]
}
