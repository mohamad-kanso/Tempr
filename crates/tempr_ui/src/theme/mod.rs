//! Theming. `Theme` is the GPUI global every component reads at render time
//! (docs/11-gpui.md → Theming); `builtin` holds the themes that ship with
//! the app. The module-level palette consts below are the old placeholder and
//! are deleted once the call sites migrate (Phase 4 stage 2).

pub mod builtin;

use std::ops::Deref;
use std::sync::Arc;

use gpui::{App, Global};
use tempr_plugin::theme::ThemeData;

/// The active theme. Cheap to clone (one `Arc`), set before the first frame
/// and replaced wholesale by `theme::CycleTheme`.
#[derive(Clone, Debug)]
pub struct Theme(Arc<ThemeData>);

impl Theme {
    pub fn new(data: ThemeData) -> Self {
        Self(Arc::new(data))
    }

    /// Translucent selection fill shared by every text component.
    pub fn selection_fill(&self) -> gpui::Rgba {
        gpui::rgba((self.colors.selection << 8) | 0x40)
    }
}

impl Deref for Theme {
    type Target = ThemeData;

    fn deref(&self) -> &ThemeData {
        &self.0
    }
}

impl Global for Theme {}

/// The active theme. Panics if the host never installed one, which is a
/// startup bug, not a runtime condition.
pub fn theme(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

pub const SURFACE: u32 = 0x1e1e2e;
pub const SURFACE_RAISED: u32 = 0x181825;
pub const SURFACE_INPUT: u32 = 0x11111b;
pub const BORDER: u32 = 0x313244;
pub const TEXT: u32 = 0xcdd6f4;
pub const TEXT_DIM: u32 = 0x6c7086;
pub const ACCENT: u32 = 0x89b4fa;
pub const SELECTION: u32 = 0x89b4fa;
pub const ERROR: u32 = 0xf38ba8;
pub const WARNING: u32 = 0xf9e2af;
pub const SUCCESS: u32 = 0xa6e3a1;

// Syntax highlight colors keyed by tree-sitter capture name (queries/highlights.scm).
pub const HL_KEYWORD: u32 = 0x89b4fa;
pub const HL_KEYWORD_OPERATOR: u32 = 0xcba6f7;
pub const HL_STRING: u32 = 0xa6e3a1;
pub const HL_NUMBER: u32 = 0xfab387;
pub const HL_COMMENT: u32 = 0x6c7086;
pub const HL_FUNCTION: u32 = 0x89dceb;
pub const HL_TYPE: u32 = 0xf9e2af;
pub const HL_OPERATOR: u32 = 0x94e2d5;
pub const HL_PUNCTUATION: u32 = 0x9399b2;
pub const EDITOR_GUTTER: u32 = 0x45475a;
pub const EDITOR_CURRENT_LINE: u32 = 0x24243a;

/// Color for a highlight kind (exhaustive: adding a kind in `tempr_editor`
/// fails to compile here until it has a colour).
pub fn highlight_color(kind: tempr_editor::HighlightKind) -> u32 {
    use tempr_editor::HighlightKind as K;
    match kind {
        K::Keyword => HL_KEYWORD,
        K::KeywordOperator => HL_KEYWORD_OPERATOR,
        K::String => HL_STRING,
        K::Number | K::Boolean => HL_NUMBER,
        K::Comment => HL_COMMENT,
        K::FunctionCall | K::Parameter => HL_FUNCTION,
        K::Type => HL_TYPE,
        K::Operator => HL_OPERATOR,
        K::Punctuation => HL_PUNCTUATION,
        K::Variable | K::Field | K::Other => TEXT,
    }
}

/// Translucent selection fill shared by every text component.
pub fn selection_fill() -> gpui::Rgba {
    gpui::rgba((SELECTION << 8) | 0x40)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempr_domain::HighlightKind;

    /// WCAG 2.x relative luminance of a `0xRRGGBB` colour.
    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((rgb >> shift) & 0xff) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// Migration guard: the dark builtin must reproduce the old palette
    /// exactly, or the first frame after the const migration would shift.
    #[test]
    fn tempr_dark_reproduces_the_placeholder_palette() {
        let dark = Theme::new(builtin::dark());
        let c = &dark.colors;

        assert_eq!(
            [
                c.surface,
                c.surface_raised,
                c.surface_input,
                c.border,
                c.text,
                c.text_dim,
                c.accent,
                c.selection,
                c.error,
                c.warning,
                c.success,
                c.gutter,
                c.current_line,
            ],
            [
                SURFACE,
                SURFACE_RAISED,
                SURFACE_INPUT,
                BORDER,
                TEXT,
                TEXT_DIM,
                ACCENT,
                SELECTION,
                ERROR,
                WARNING,
                SUCCESS,
                EDITOR_GUTTER,
                EDITOR_CURRENT_LINE,
            ]
        );
        for kind in HighlightKind::ALL {
            assert_eq!(
                dark.highlight_color(kind),
                highlight_color(kind),
                "{kind:?}"
            );
        }
        assert_eq!(dark.selection_fill(), selection_fill());
    }

    #[test]
    fn body_text_is_readable_in_both_builtins() {
        for data in builtin::all() {
            let c = data.colors;
            for surface in [c.surface, c.surface_raised] {
                let ratio = contrast(c.text, surface);
                assert!(
                    ratio >= 4.5,
                    "{}: text on {surface:06x} is {ratio:.2}:1, below WCAG AA",
                    data.name
                );
            }
        }
    }

    #[test]
    fn builtins_are_named_uniquely_in_walk_order() {
        let names: Vec<_> = builtin::all().iter().map(|t| t.name.to_string()).collect();
        assert_eq!(names, [builtin::DARK_NAME, builtin::LIGHT_NAME]);
        assert!(
            names.windows(2).all(|w| w[0] < w[1]),
            "must be name-ordered"
        );
    }

    #[test]
    fn appearance_matches_the_surface_brightness() {
        for data in builtin::all() {
            let light_surface = luminance(data.colors.surface) > 0.5;
            assert_eq!(
                light_surface,
                data.appearance == tempr_plugin::theme::Appearance::Light,
                "{}",
                data.name
            );
        }
    }

    #[gpui::test]
    fn the_global_is_what_components_read(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            cx.set_global(Theme::new(builtin::light()));
            assert_eq!(theme(cx).name.as_ref(), builtin::LIGHT_NAME);
            cx.set_global(Theme::new(builtin::dark()));
            assert_eq!(theme(cx).name.as_ref(), builtin::DARK_NAME);
        });
    }
}
