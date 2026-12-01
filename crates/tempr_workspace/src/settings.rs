//! User-level settings (`~/.config/tempr/settings.toml`) — the middle layer of
//! the three-layer settings model in docs/04-workspace.md. Workspace-level
//! overrides live in `workspace.toml` (`WorkspaceManifest::keybindings`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::WorkspaceError;

pub use tempr_domain::KeybindingOverrides;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserSettings {
    #[serde(default)]
    pub keybindings: KeybindingOverrides,
    #[serde(default)]
    pub theme: ThemeSettings,
}

/// `[theme]` in `settings.toml`. Both keys are optional; validation (is the
/// name registered, is the accent a `#rrggbb`) belongs to the theme service,
/// which falls back instead of failing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeSettings {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
}

/// `~/.config/tempr/settings.toml` (platform config dir), if resolvable.
pub fn user_settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("tempr").join("settings.toml"))
}

/// Parse the TOML text of a settings file.
pub fn parse_user_settings(text: &str) -> Result<UserSettings, WorkspaceError> {
    toml::from_str(text).map_err(|e| WorkspaceError::Corrupted {
        reason: format!("settings.toml: {e}"),
    })
}

/// Load settings from `path`; a missing file is not an error (defaults).
pub fn load_user_settings_from(path: &Path) -> Result<UserSettings, WorkspaceError> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_user_settings(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(UserSettings::default()),
        Err(e) => Err(WorkspaceError::Io(e)),
    }
}

/// Record the chosen theme in `settings.toml`, leaving every other key and
/// comment as the user wrote it. Blocking I/O: call it off the UI thread.
///
/// The write goes to a uniquely named temp file next to the target and is
/// renamed over it, so a crash or a concurrent write never leaves a torn
/// file. A settings file that does not parse is left alone and reported:
/// overwriting it would destroy what the user was in the middle of editing.
pub fn save_theme_choice(path: &Path, name: &str) -> Result<(), WorkspaceError> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(WorkspaceError::Io(e)),
    };
    let mut doc: toml_edit::DocumentMut =
        existing.parse().map_err(|e| WorkspaceError::Corrupted {
            reason: format!("settings.toml: {e}"),
        })?;
    doc["theme"]["name"] = toml_edit::value(name);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map_or_else(|| "settings.toml".into(), |n| n.to_string_lossy());
    let temp = path.with_file_name(format!("{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    std::fs::write(&temp, doc.to_string())?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })?;
    Ok(())
}

/// Load the user's settings from the platform config dir.
pub fn load_user_settings() -> Result<UserSettings, WorkspaceError> {
    match user_settings_path() {
        Some(p) => load_user_settings_from(&p),
        None => Ok(UserSettings::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keybindings_table() {
        let s = parse_user_settings(
            r#"
[keybindings]
"main_window::RunQuery" = ["f5", "ctrl-enter"]
"main_window::Quit" = []
"#,
        )
        .unwrap();
        assert_eq!(
            s.keybindings["main_window::RunQuery"],
            vec!["f5", "ctrl-enter"]
        );
        assert!(s.keybindings["main_window::Quit"].is_empty());
    }

    #[test]
    fn empty_and_missing_are_defaults() {
        assert_eq!(parse_user_settings("").unwrap(), UserSettings::default());
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.toml");
        assert_eq!(
            load_user_settings_from(&missing).unwrap(),
            UserSettings::default()
        );
    }

    #[test]
    fn parses_the_theme_table() {
        let s =
            parse_user_settings("[theme]\nname = \"tempr-light\"\naccent = \"#ff8800\"\n").unwrap();
        assert_eq!(s.theme.name.as_deref(), Some("tempr-light"));
        assert_eq!(s.theme.accent.as_deref(), Some("#ff8800"));
        assert_eq!(
            parse_user_settings("").unwrap().theme,
            ThemeSettings::default()
        );
    }

    #[test]
    fn saving_a_theme_keeps_other_keys_and_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "# my keys\n[keybindings]\n\"main_window::Quit\" = [\"ctrl-q\"] # quit\n\n[theme]\naccent = \"#112233\"\n",
        )
        .unwrap();

        save_theme_choice(&path, "tempr-light").unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("# my keys") && text.contains("# quit"),
            "{text}"
        );
        let s = parse_user_settings(&text).unwrap();
        assert_eq!(s.keybindings["main_window::Quit"], vec!["ctrl-q"]);
        assert_eq!(s.theme.name.as_deref(), Some("tempr-light"));
        assert_eq!(s.theme.accent.as_deref(), Some("#112233"));
    }

    #[test]
    fn saving_creates_the_file_and_its_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join("config")
            .join("tempr")
            .join("settings.toml");

        save_theme_choice(&path, "tempr-dark").unwrap();

        let s = load_user_settings_from(&path).unwrap();
        assert_eq!(s.theme.name.as_deref(), Some("tempr-dark"));
    }

    #[test]
    fn a_corrupt_file_is_reported_and_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "[keybindings\nbroken").unwrap();

        let err = save_theme_choice(&path, "tempr-light").unwrap_err();

        assert!(matches!(err, WorkspaceError::Corrupted { .. }));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[keybindings\nbroken"
        );
    }

    #[test]
    fn concurrent_saves_never_tear_the_file_or_leave_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        std::thread::scope(|scope| {
            for name in names {
                let path = path.clone();
                scope.spawn(move || save_theme_choice(&path, name).unwrap());
            }
        });

        let s = load_user_settings_from(&path).unwrap();
        assert!(names.contains(&s.theme.name.as_deref().unwrap()));
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "settings.toml")
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn malformed_is_an_error_not_a_panic() {
        assert!(matches!(
            parse_user_settings("keybindings = 3"),
            Err(WorkspaceError::Corrupted { .. })
        ));
    }
}
