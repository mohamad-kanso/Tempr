//! Theme data a plugin may register and the host resolves (docs/08-plugin-api.md,
//! spec §6). A theme is plain data: no behaviour, no trait, selection by name
//! (decision 4 of the Phase 4 design).

use gpui::SharedString;
use tempr_domain::HighlightKind;
use thiserror::Error;

/// Whether a theme sits on a light or a dark surface. Lets the host pick a
/// matching default and lets plugins style their own widgets to suit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// UI colours as `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeColors {
    pub surface: u32,
    pub surface_raised: u32,
    pub surface_input: u32,
    pub border: u32,
    pub text: u32,
    pub text_dim: u32,
    pub accent: u32,
    pub selection: u32,
    pub error: u32,
    pub warning: u32,
    pub success: u32,
    pub gutter: u32,
    pub current_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeFonts {
    pub ui_family: SharedString,
    pub ui_size: f32,
    pub mono_family: SharedString,
    pub mono_size: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeData {
    /// Unique selection key, e.g. `tempr-dark`.
    pub name: SharedString,
    pub appearance: Appearance,
    pub colors: ThemeColors,
    /// Foreground for each highlight kind, indexed by `HighlightKind::index`.
    pub highlight: [u32; HighlightKind::COUNT],
    pub fonts: ThemeFonts,
}

impl ThemeData {
    pub fn highlight_color(&self, kind: HighlightKind) -> u32 {
        self.highlight[kind.index()]
    }

    /// The same theme with its accent replaced. Only `colors.accent` changes:
    /// selection and syntax colours keep the theme's own values (spec §6.3).
    #[must_use]
    pub fn with_accent(mut self, accent: u32) -> Self {
        self.colors.accent = accent;
        self
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("`{0}` is not a `#rrggbb` colour")]
pub struct InvalidAccent(pub String);

/// Parse a `#rrggbb` accent (case-insensitive, six digits, leading `#`).
pub fn parse_accent(input: &str) -> Result<u32, InvalidAccent> {
    let digits = input
        .strip_prefix('#')
        .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| InvalidAccent(input.to_string()))?;
    u32::from_str_radix(digits, 16).map_err(|_| InvalidAccent(input.to_string()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample(name: &'static str) -> ThemeData {
        ThemeData {
            name: name.into(),
            appearance: Appearance::Dark,
            colors: ThemeColors {
                surface: 0x101010,
                surface_raised: 0x202020,
                surface_input: 0x080808,
                border: 0x303030,
                text: 0xeeeeee,
                text_dim: 0x888888,
                accent: 0x3366ff,
                selection: 0x224488,
                error: 0xff0000,
                warning: 0xffaa00,
                success: 0x00cc66,
                gutter: 0x444444,
                current_line: 0x181818,
            },
            highlight: [0xabcdef; HighlightKind::COUNT],
            fonts: ThemeFonts {
                ui_family: "sans".into(),
                ui_size: 14.0,
                mono_family: "monospace".into(),
                mono_size: 13.0,
            },
        }
    }

    #[test]
    fn an_accent_override_changes_the_accent_and_nothing_else() {
        let base = sample("t");
        let themed = base.clone().with_accent(0x112233);

        assert_eq!(themed.colors.accent, 0x112233);
        assert_eq!(
            ThemeColors {
                accent: base.colors.accent,
                ..themed.colors
            },
            base.colors
        );
        assert_eq!(themed.highlight, base.highlight);
        assert_eq!(themed.fonts, base.fonts);
    }

    #[test]
    fn highlight_colours_are_looked_up_by_kind() {
        let mut theme = sample("t");
        theme.highlight[HighlightKind::Comment.index()] = 0x123456;

        assert_eq!(theme.highlight_color(HighlightKind::Comment), 0x123456);
        assert_eq!(theme.highlight_color(HighlightKind::Keyword), 0xabcdef);
    }

    #[test]
    fn accents_parse_as_hash_rrggbb_only() {
        assert_eq!(parse_accent("#89b4fa"), Ok(0x89b4fa));
        assert_eq!(parse_accent("#89B4FA"), Ok(0x89b4fa));
        for bad in [
            "89b4fa", "#89b4f", "#89b4fa0", "#89b4fg", "", "#", "# 89b4f",
        ] {
            assert!(parse_accent(bad).is_err(), "{bad:?} must be rejected");
        }
    }
}
