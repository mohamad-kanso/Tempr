//! Theme resolution and persistence (Phase 4 stage 2, D42).
//!
//! The views read the active theme from a GPUI global and dispatch
//! `theme::CycleTheme`; everything in between lives here, so no view parses
//! hex, merges registries or touches `settings.toml` (D6).
//!
//! Resolution runs once at startup: builtin themes, then plugin themes (a
//! plugin may not reuse a builtin name), then `[theme]` in the user's
//! settings. A bad name or accent never blocks startup: it falls back and
//! reports one notice for the status bar (same policy as keybindings, D23).

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use tempr_plugin::theme::{ThemeData, parse_accent};
use tempr_workspace::{ThemeSettings, WorkspaceError, save_theme_choice};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeError {
    #[error("no builtin theme was provided, so there is nothing to fall back to")]
    NoBuiltinThemes,
}

/// The service plus the notice to show on first paint, if resolution fell back.
pub struct ThemeStartup {
    pub service: Arc<ThemeService>,
    pub notice: Option<String>,
}

pub struct ThemeService {
    /// Name-ordered, names unique, never empty.
    themes: Vec<ThemeData>,
    accent: Option<u32>,
    settings_path: Option<PathBuf>,
    active: RwLock<usize>,
    /// Serialises write-backs so the file always ends at the latest choice.
    write_lock: Mutex<()>,
}

impl ThemeService {
    /// Merge the registries and apply the user's `[theme]` settings.
    /// `default_name` must name one of `builtin`; it is the fallback.
    pub fn resolve(
        builtin: Vec<ThemeData>,
        plugin: Vec<ThemeData>,
        default_name: &str,
        settings: &ThemeSettings,
        settings_path: Option<PathBuf>,
    ) -> Result<ThemeStartup, ThemeError> {
        if builtin.is_empty() {
            return Err(ThemeError::NoBuiltinThemes);
        }
        let mut notices = Vec::new();

        let mut themes = builtin;
        for theme in plugin {
            if themes.iter().any(|t| t.name == theme.name) {
                notices.push(format!(
                    "plugin theme `{}` ignored: the name is already taken",
                    theme.name
                ));
            } else {
                themes.push(theme);
            }
        }
        themes.sort_by(|a, b| a.name.cmp(&b.name));

        let default = themes
            .iter()
            .position(|t| t.name.as_ref() == default_name)
            .unwrap_or_else(|| {
                notices.push(format!(
                    "default theme `{default_name}` is not registered; using `{}`",
                    themes[0].name
                ));
                0
            });
        let active = match settings.name.as_deref() {
            None => default,
            Some(wanted) => themes
                .iter()
                .position(|t| t.name.as_ref() == wanted)
                .unwrap_or_else(|| {
                    notices.push(format!(
                        "theme `{wanted}` is not registered; using `{}`",
                        themes[default].name
                    ));
                    default
                }),
        };
        let accent = settings
            .accent
            .as_deref()
            .and_then(|raw| match parse_accent(raw) {
                Ok(accent) => Some(accent),
                Err(error) => {
                    notices.push(format!("{error}; accent override ignored"));
                    None
                }
            });

        for notice in &notices {
            tracing::warn!(notice, "theme resolution fell back");
        }
        Ok(ThemeStartup {
            service: Arc::new(Self {
                themes,
                accent,
                settings_path,
                active: RwLock::new(active),
                write_lock: Mutex::new(()),
            }),
            notice: (!notices.is_empty()).then(|| notices.join("; ")),
        })
    }

    /// Resolve with no `[theme]` settings: the default theme, no overrides.
    /// For hosts and tests that have no settings file to read.
    pub fn resolve_defaults(
        builtin: Vec<ThemeData>,
        default_name: &str,
        settings_path: Option<PathBuf>,
    ) -> Result<ThemeStartup, ThemeError> {
        Self::resolve(
            builtin,
            Vec::new(),
            default_name,
            &ThemeSettings::default(),
            settings_path,
        )
    }

    /// Registered theme names in the order `cycle` walks them.
    pub fn names(&self) -> Vec<String> {
        self.themes.iter().map(|t| t.name.to_string()).collect()
    }

    pub fn active_name(&self) -> String {
        self.themes[*self.active.read()].name.to_string()
    }

    /// The active theme with the accent override applied.
    pub fn active(&self) -> ThemeData {
        self.with_accent(self.themes[*self.active.read()].clone())
    }

    /// Move to the next theme in name order, wrapping, and return it.
    pub fn cycle(&self) -> ThemeData {
        let mut active = self.active.write();
        *active = (*active + 1) % self.themes.len();
        self.with_accent(self.themes[*active].clone())
    }

    /// Select a theme by name. `None` (and no change) if it is not registered.
    pub fn select(&self, name: &str) -> Option<ThemeData> {
        let index = self.themes.iter().position(|t| t.name.as_ref() == name)?;
        *self.active.write() = index;
        Some(self.with_accent(self.themes[index].clone()))
    }

    /// Write the active theme's name to `settings.toml` on a blocking thread.
    /// No config directory means nothing to write, which is not an error.
    pub async fn persist(self: &Arc<Self>) -> Result<(), WorkspaceError> {
        let Some(path) = self.settings_path.clone() else {
            return Ok(());
        };
        let service = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let _serialised = service.write_lock.lock();
            // Read the choice under the lock: a slower earlier write then
            // still lands the newest name, never an older one.
            save_theme_choice(&path, &service.active_name())
        })
        .await
        .map_err(|e| WorkspaceError::Io(std::io::Error::other(e)))?
    }

    fn with_accent(&self, theme: ThemeData) -> ThemeData {
        match self.accent {
            Some(accent) => theme.with_accent(accent),
            None => theme,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempr_domain::HighlightKind;
    use tempr_plugin::theme::{Appearance, ThemeColors, ThemeFonts};

    fn theme(name: &'static str, accent: u32) -> ThemeData {
        ThemeData {
            name: name.into(),
            appearance: Appearance::Dark,
            colors: ThemeColors {
                surface: 0,
                surface_raised: 0,
                surface_input: 0,
                border: 0,
                text: 0,
                text_dim: 0,
                accent,
                selection: 0,
                error: 0,
                warning: 0,
                success: 0,
                gutter: 0,
                current_line: 0,
            },
            highlight: [0; HighlightKind::COUNT],
            fonts: ThemeFonts {
                ui_family: "sans".into(),
                ui_size: 14.0,
                mono_family: "monospace".into(),
                mono_size: 14.0,
            },
        }
    }

    fn builtins() -> Vec<ThemeData> {
        vec![theme("tempr-dark", 1), theme("tempr-light", 2)]
    }

    fn start(settings: &ThemeSettings, plugin: Vec<ThemeData>) -> ThemeStartup {
        ThemeService::resolve(builtins(), plugin, "tempr-dark", settings, None).unwrap()
    }

    #[test]
    fn no_settings_means_the_default_theme_and_no_notice() {
        let startup = start(&ThemeSettings::default(), vec![]);

        assert_eq!(startup.service.active_name(), "tempr-dark");
        assert_eq!(startup.notice, None);
    }

    #[test]
    fn a_registered_name_is_selected() {
        let settings = ThemeSettings {
            name: Some("tempr-light".into()),
            accent: None,
        };

        assert_eq!(
            start(&settings, vec![]).service.active_name(),
            "tempr-light"
        );
    }

    #[test]
    fn an_unknown_name_falls_back_to_the_default_with_one_notice() {
        let settings = ThemeSettings {
            name: Some("solarized".into()),
            accent: None,
        };

        let startup = start(&settings, vec![]);

        assert_eq!(startup.service.active_name(), "tempr-dark");
        let notice = startup.notice.expect("a notice");
        assert!(
            notice.contains("solarized") && notice.contains("tempr-dark"),
            "{notice}"
        );
    }

    #[test]
    fn an_accent_override_applies_to_the_active_theme_and_survives_cycling() {
        let settings = ThemeSettings {
            name: None,
            accent: Some("#ff8800".into()),
        };
        let service = start(&settings, vec![]).service;

        assert_eq!(service.active().colors.accent, 0xff8800);
        assert_eq!(service.cycle().colors.accent, 0xff8800);
    }

    #[test]
    fn a_malformed_accent_is_ignored_with_a_notice() {
        let settings = ThemeSettings {
            name: None,
            accent: Some("orange".into()),
        };

        let startup = start(&settings, vec![]);

        assert_eq!(startup.service.active().colors.accent, 1);
        assert!(startup.notice.expect("a notice").contains("orange"));
    }

    #[test]
    fn a_plugin_theme_is_added_but_may_not_shadow_a_builtin() {
        let startup = start(
            &ThemeSettings::default(),
            vec![theme("midnight", 3), theme("tempr-dark", 99)],
        );

        assert_eq!(
            startup.service.names(),
            ["midnight", "tempr-dark", "tempr-light"]
        );
        assert_eq!(
            startup.service.select("tempr-dark").unwrap().colors.accent,
            1
        );
        assert!(startup.notice.expect("a notice").contains("tempr-dark"));
    }

    #[test]
    fn cycling_walks_name_order_and_wraps() {
        let service = start(&ThemeSettings::default(), vec![theme("midnight", 3)]).service;
        assert_eq!(service.active_name(), "tempr-dark");

        let walked: Vec<_> = (0..3).map(|_| service.cycle().name.to_string()).collect();

        assert_eq!(walked, ["tempr-light", "midnight", "tempr-dark"]);
    }

    #[test]
    fn selecting_an_unknown_name_changes_nothing() {
        let service = start(&ThemeSettings::default(), vec![]).service;

        assert!(service.select("nope").is_none());
        assert_eq!(service.active_name(), "tempr-dark");
    }

    #[test]
    fn a_default_that_is_not_registered_is_reported() {
        let startup =
            ThemeService::resolve(builtins(), vec![], "nope", &ThemeSettings::default(), None)
                .unwrap();

        assert_eq!(startup.service.active_name(), "tempr-dark");
        assert!(startup.notice.expect("a notice").contains("nope"));
    }

    #[test]
    fn resolution_needs_at_least_one_builtin() {
        let result = ThemeService::resolve(
            vec![],
            vec![theme("midnight", 3)],
            "tempr-dark",
            &ThemeSettings::default(),
            None,
        );

        assert!(matches!(result, Err(ThemeError::NoBuiltinThemes)));
    }

    #[tokio::test]
    async fn persist_writes_the_active_name_and_keeps_the_rest_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "[keybindings]\n\"main_window::Quit\" = [\"ctrl-q\"]\n",
        )
        .unwrap();
        let service = ThemeService::resolve(
            builtins(),
            vec![],
            "tempr-dark",
            &ThemeSettings::default(),
            Some(path.clone()),
        )
        .unwrap()
        .service;

        service.cycle();
        service.persist().await.unwrap();

        let saved = tempr_workspace::load_user_settings_from(&path).unwrap();
        assert_eq!(saved.theme.name.as_deref(), Some("tempr-light"));
        assert_eq!(saved.keybindings["main_window::Quit"], vec!["ctrl-q"]);
    }

    #[tokio::test]
    async fn persist_without_a_config_directory_is_a_no_op() {
        let service = start(&ThemeSettings::default(), vec![]).service;

        service.persist().await.unwrap();
    }
}
