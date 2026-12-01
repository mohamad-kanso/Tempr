//! Theming. `Theme` is the GPUI global every component reads at render time
//! (docs/11-gpui.md → Theming); `builtin` holds the themes that ship with
//! the app. There are no palette consts: a colour is read from the theme.

pub mod builtin;

use std::ops::Deref;
use std::sync::{Arc, OnceLock};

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

/// An owned handle to the active theme, for a render function that also
/// needs `cx` mutably.
pub fn active(cx: &App) -> Theme {
    theme(cx).clone()
}

/// The active theme. The binary installs the resolved theme before the first
/// frame; if none is installed (a component test, or a mis-wired host) the
/// builtin dark theme answers instead of panicking in `render`.
pub fn theme(cx: &App) -> &Theme {
    static FALLBACK: OnceLock<Theme> = OnceLock::new();
    cx.try_global::<Theme>()
        .unwrap_or_else(|| FALLBACK.get_or_init(|| Theme::new(builtin::dark())))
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

    /// Golden values: `tempr-dark` is the palette the app shipped with, so the
    /// first frame after the const migration must not shift.
    #[test]
    fn tempr_dark_is_the_palette_the_app_shipped_with() {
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
                0x1e1e2e, 0x181825, 0x11111b, 0x313244, 0xcdd6f4, 0x6c7086, 0x89b4fa, 0x89b4fa,
                0xf38ba8, 0xf9e2af, 0xa6e3a1, 0x45475a, 0x24243a,
            ]
        );
        let expected = |kind: HighlightKind| match kind {
            HighlightKind::Keyword => 0x89b4fa,
            HighlightKind::KeywordOperator => 0xcba6f7,
            HighlightKind::String => 0xa6e3a1,
            HighlightKind::Number | HighlightKind::Boolean => 0xfab387,
            HighlightKind::Comment => 0x6c7086,
            HighlightKind::FunctionCall | HighlightKind::Parameter => 0x89dceb,
            HighlightKind::Type => 0xf9e2af,
            HighlightKind::Operator => 0x94e2d5,
            HighlightKind::Punctuation => 0x9399b2,
            HighlightKind::Variable | HighlightKind::Field | HighlightKind::Other => 0xcdd6f4,
        };
        for kind in HighlightKind::ALL {
            assert_eq!(dark.highlight_color(kind), expected(kind), "{kind:?}");
        }
        assert_eq!(dark.selection_fill(), gpui::rgba((0x89b4fa << 8) | 0x40));
    }

    /// The exit criterion for stage 2: no component hard-codes a colour or
    /// reaches for a removed palette const, so a theme switch cannot leave
    /// a placeholder behind. Scans non-test code outside `theme/`.
    #[test]
    fn components_hard_code_no_colours() {
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "theme") {
                        sources(&path, out);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&root, &mut files);
        assert!(files.len() > 5, "the scan found no sources under {root:?}");

        let mut offenders = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let production = text.split("#[cfg(test)]").next().unwrap();
            for (n, line) in production.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                let hex = code.match_indices("0x").any(|(i, _)| {
                    code[i + 2..]
                        .chars()
                        .take_while(char::is_ascii_hexdigit)
                        .count()
                        == 6
                });
                let removed_const = code.contains("theme::")
                    && code
                        .split("theme::")
                        .skip(1)
                        .any(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
                let named = [
                    "white()", "black()", "red()", "green()", "blue()", "yellow()", "hsla(",
                    "rgba(",
                ]
                .iter()
                .any(|call| {
                    // A call, not the tail of another identifier (`anchored()`).
                    code.match_indices(call).any(|(i, _)| {
                        !code[..i]
                            .chars()
                            .next_back()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_')
                    })
                });
                if hex || removed_const || named {
                    offenders.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "hard-coded colours:\n{}",
            offenders.join("\n")
        );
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
