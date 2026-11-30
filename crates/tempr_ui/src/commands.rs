//! The typed command catalog: every user action in the UI as a GPUI action
//! type plus its palette metadata (docs/05-services.md → CommandService,
//! D23). `CommandService` holds the metadata and resolved keybindings; this
//! module knows how to turn a command id back into a concrete GPUI action
//! (for dispatch) and a `KeyBinding` (for `cx.bind_keys`).
//!
//! Adding an action = adding one `spec::<A>()` line here. There is no other
//! keybinding table anywhere: this catalog *is* the keyboard-only audit.

use std::sync::Arc;

use gpui::{Action, App, KeyBinding, Keystroke, Window};
use tempr_domain::CommandId;
use tempr_plugin::{PluginCommand, PluginCommandSpec};
use tempr_services::{CommandContribution, CommandService};

use crate::components::completion_popup as completion;
use crate::components::editor_view as ed;
use crate::components::input;
use crate::components::palette;
use crate::main_window;

/// One catalog entry: metadata plus constructors for the typed action.
pub struct CommandSpec {
    pub id: CommandId,
    pub title: &'static str,
    pub category: &'static str,
    pub context: Option<&'static str>,
    pub default_keystrokes: &'static [&'static str],
    /// Not offered in palette search (palette navigation, toggle itself).
    pub hidden: bool,
    make_action: fn() -> Box<dyn Action>,
    make_binding: fn(&str, Option<&str>) -> KeyBinding,
}

impl CommandSpec {
    pub fn action(&self) -> Box<dyn Action> {
        (self.make_action)()
    }

    /// A binding for this command, or `None` if `keystrokes` does not parse
    /// (user-provided overrides must never panic).
    pub fn binding(&self, keystrokes: &str) -> Option<KeyBinding> {
        let valid = !keystrokes.trim().is_empty()
            && keystrokes.split_whitespace().all(is_fireable_keystroke);
        valid.then(|| (self.make_binding)(keystrokes, self.context))
    }

    pub fn contribution(&self) -> CommandContribution {
        CommandContribution {
            id: self.id.clone(),
            title: self.title.to_string(),
            category: self.category.to_string(),
            context: self.context.map(str::to_string),
            default_keystrokes: self
                .default_keystrokes
                .iter()
                .map(|k| k.to_string())
                .collect(),
            hidden: self.hidden,
        }
    }

    fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }
}

/// gpui parses almost any string ("ctrl+enter" becomes a key literally named
/// `ctrl+enter`); require the key part to be one character or a known key
/// name so mistyped overrides are rejected instead of silently dead.
fn is_fireable_keystroke(source: &str) -> bool {
    const NAMED: &[&str] = &[
        "enter",
        "escape",
        "tab",
        "backspace",
        "delete",
        "space",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "pageup",
        "pagedown",
        "insert",
    ];
    let Ok(ks) = Keystroke::parse(source) else {
        return false;
    };
    let key = ks.key.as_str();
    key.chars().count() == 1
        || NAMED.contains(&key)
        || (key.len() <= 3
            && key.starts_with('f')
            && key[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)))
}

fn spec<A: Action + Default>(
    title: &'static str,
    category: &'static str,
    context: Option<&'static str>,
    default_keystrokes: &'static [&'static str],
) -> CommandSpec {
    CommandSpec {
        id: CommandId::new(A::default().name()),
        title,
        category,
        context,
        default_keystrokes,
        hidden: false,
        make_action: || Box::new(A::default()),
        make_binding: |keys, ctx| KeyBinding::new(keys, A::default(), ctx),
    }
}

/// Main-window commands are suspended while the palette overlay is open
/// (the palette is rendered inside the main window's dispatch node).
const MW: Option<&str> = Some(main_window::KEY_CONTEXT_NOT_PALETTE);
const IN: Option<&str> = Some(input::KEY_CONTEXT);
const PAL: Option<&str> = Some(palette::KEY_CONTEXT);
const ED: Option<&str> = Some(ed::KEY_CONTEXT);
const COMPL: Option<&str> = Some(completion::BINDING_CONTEXT);

/// Every core command. Order here is only the fallback for the palette
/// (it sorts by category/title anyway).
pub fn core_commands() -> Vec<CommandSpec> {
    use main_window as mw;
    vec![
        // Query
        spec::<mw::RunQuery>("Run Query", "Query", MW, &["ctrl-enter", "cmd-enter"]),
        spec::<mw::CancelQuery>("Cancel Query", "Query", MW, &["escape"]),
        // View
        spec::<mw::TogglePalette>(
            "Toggle Command Palette",
            "View",
            None,
            &["ctrl-shift-p", "cmd-shift-p"],
        )
        .hidden(),
        spec::<mw::DebugScrollBenchmark>(
            "Debug: Scroll Benchmark",
            "View",
            MW,
            &["ctrl-shift-b", "cmd-shift-b"],
        ),
        spec::<mw::Refresh>(
            "Schema: Refresh",
            "Schema",
            MW,
            &["ctrl-shift-r", "cmd-shift-r"],
        ),
        spec::<mw::CycleTheme>("Theme: Cycle", "View", MW, &["ctrl-alt-t", "cmd-alt-t"]),
        spec::<mw::RefreshIncremental>(
            "Schema: Refresh (Incremental)",
            "Schema",
            MW,
            &["ctrl-alt-r", "cmd-alt-r"],
        ),
        spec::<mw::RefreshAllSchemas>(
            "Schema: Refresh All Schemas",
            "Schema",
            MW,
            &["ctrl-alt-shift-r", "cmd-alt-shift-r"],
        ),
        // Application
        spec::<mw::Quit>("Quit", "Application", None, &["ctrl-q", "cmd-q"]),
        // Palette (only while it is open)
        spec::<palette::SelectNext>("Palette: Next Item", "Palette", PAL, &["down", "ctrl-n"])
            .hidden(),
        spec::<palette::SelectPrev>("Palette: Previous Item", "Palette", PAL, &["up", "ctrl-p"])
            .hidden(),
        spec::<palette::Dismiss>("Palette: Close", "Palette", PAL, &["escape"]).hidden(),
        // Editor (multi-line SQL editor)
        spec::<ed::RunAll>(
            "Run All Statements",
            "Query",
            ED,
            &["ctrl-shift-enter", "cmd-shift-enter"],
        ),
        spec::<ed::MoveLeft>("Editor: Move Left", "Editor", ED, &["left"]),
        spec::<ed::MoveRight>("Editor: Move Right", "Editor", ED, &["right"]),
        spec::<ed::MoveUp>("Editor: Move Up", "Editor", ED, &["up"]),
        spec::<ed::MoveDown>("Editor: Move Down", "Editor", ED, &["down"]),
        spec::<ed::SelectLeft>("Editor: Select Left", "Editor", ED, &["shift-left"]),
        spec::<ed::SelectRight>("Editor: Select Right", "Editor", ED, &["shift-right"]),
        spec::<ed::SelectUp>("Editor: Select Up", "Editor", ED, &["shift-up"]),
        spec::<ed::SelectDown>("Editor: Select Down", "Editor", ED, &["shift-down"]),
        spec::<ed::WordLeft>(
            "Editor: Word Left",
            "Editor",
            ED,
            &["ctrl-left", "alt-left"],
        ),
        spec::<ed::WordRight>(
            "Editor: Word Right",
            "Editor",
            ED,
            &["ctrl-right", "alt-right"],
        ),
        spec::<ed::SelectWordLeft>(
            "Editor: Select Word Left",
            "Editor",
            ED,
            &["ctrl-shift-left", "alt-shift-left"],
        ),
        spec::<ed::SelectWordRight>(
            "Editor: Select Word Right",
            "Editor",
            ED,
            &["ctrl-shift-right", "alt-shift-right"],
        ),
        spec::<ed::LineStart>("Editor: Line Start", "Editor", ED, &["home"]),
        spec::<ed::LineEnd>("Editor: Line End", "Editor", ED, &["end"]),
        spec::<ed::SelectLineStart>(
            "Editor: Select to Line Start",
            "Editor",
            ED,
            &["shift-home"],
        ),
        spec::<ed::SelectLineEnd>("Editor: Select to Line End", "Editor", ED, &["shift-end"]),
        spec::<ed::DocumentStart>(
            "Editor: Document Start",
            "Editor",
            ED,
            &["ctrl-home", "cmd-up"],
        ),
        spec::<ed::DocumentEnd>(
            "Editor: Document End",
            "Editor",
            ED,
            &["ctrl-end", "cmd-down"],
        ),
        spec::<ed::SelectAll>("Editor: Select All", "Editor", ED, &["ctrl-a", "cmd-a"]),
        spec::<ed::Backspace>("Editor: Backspace", "Editor", ED, &["backspace"]),
        spec::<ed::Delete>("Editor: Delete", "Editor", ED, &["delete"]),
        spec::<ed::Newline>("Editor: New Line", "Editor", ED, &["enter"]),
        spec::<ed::Tab>("Editor: Indent", "Editor", ED, &["tab"]),
        spec::<ed::Undo>("Editor: Undo", "Editor", ED, &["ctrl-z", "cmd-z"]),
        spec::<ed::Redo>(
            "Editor: Redo",
            "Editor",
            ED,
            &["ctrl-shift-z", "ctrl-y", "cmd-shift-z"],
        ),
        spec::<ed::Copy>("Editor: Copy", "Editor", ED, &["ctrl-c", "cmd-c"]),
        spec::<ed::Cut>("Editor: Cut", "Editor", ED, &["ctrl-x", "cmd-x"]),
        spec::<ed::Paste>("Editor: Paste", "Editor", ED, &["ctrl-v", "cmd-v"]),
        spec::<ed::DeleteLine>(
            "Editor: Delete Line",
            "Editor",
            ED,
            &["ctrl-shift-k", "cmd-shift-k"],
        ),
        spec::<ed::DuplicateLine>(
            "Editor: Duplicate Line",
            "Editor",
            ED,
            &["ctrl-shift-d", "cmd-shift-d"],
        ),
        spec::<ed::MoveLineUp>("Editor: Move Line Up", "Editor", ED, &["alt-up"]),
        spec::<ed::MoveLineDown>("Editor: Move Line Down", "Editor", ED, &["alt-down"]),
        spec::<ed::TriggerCompletion>("Editor: Trigger Completion", "Editor", ED, &["ctrl-space"]),
        spec::<ed::Hover>("Editor: Show Hover", "Editor", ED, &["ctrl-k ctrl-i"]),
        spec::<ed::NextDiagnostic>("Editor: Next Diagnostic", "Editor", ED, &["f8"]),
        spec::<ed::PrevDiagnostic>("Editor: Previous Diagnostic", "Editor", ED, &["shift-f8"]),
        spec::<completion::Next>(
            "Completion: Next Item",
            "Completion",
            COMPL,
            &["down", "ctrl-n"],
        )
        .hidden(),
        spec::<completion::Prev>(
            "Completion: Previous Item",
            "Completion",
            COMPL,
            &["up", "ctrl-p"],
        )
        .hidden(),
        spec::<completion::Accept>("Completion: Accept", "Completion", COMPL, &["enter", "tab"])
            .hidden(),
        spec::<completion::Dismiss>("Completion: Dismiss", "Completion", COMPL, &["escape"])
            .hidden(),
        // Edit (single-line Input — now only the palette's query box, so
        // hidden from search: they cannot fire from the editor)
        spec::<input::Backspace>("Edit: Backspace", "Edit", IN, &["backspace"]).hidden(),
        spec::<input::Delete>("Edit: Delete", "Edit", IN, &["delete"]).hidden(),
        spec::<input::Left>("Edit: Move Left", "Edit", IN, &["left"]).hidden(),
        spec::<input::Right>("Edit: Move Right", "Edit", IN, &["right"]).hidden(),
        spec::<input::SelectLeft>("Edit: Select Left", "Edit", IN, &["shift-left"]).hidden(),
        spec::<input::SelectRight>("Edit: Select Right", "Edit", IN, &["shift-right"]).hidden(),
        spec::<input::SelectAll>("Edit: Select All", "Edit", IN, &["ctrl-a", "cmd-a"]).hidden(),
        spec::<input::Home>("Edit: Line Start", "Edit", IN, &["home"]).hidden(),
        spec::<input::End>("Edit: Line End", "Edit", IN, &["end"]).hidden(),
        spec::<input::Paste>("Edit: Paste", "Edit", IN, &["ctrl-v", "cmd-v"]).hidden(),
        spec::<input::Cut>("Edit: Cut", "Edit", IN, &["ctrl-x", "cmd-x"]).hidden(),
        spec::<input::Copy>("Edit: Copy", "Edit", IN, &["ctrl-c", "cmd-c"]).hidden(),
        spec::<input::Submit>("Edit: Submit", "Edit", IN, &["enter"]).hidden(),
    ]
}

/// Register the catalog with the service and bind the *resolved* keystrokes
/// (defaults overridden by user/workspace layers already set on the
/// service). Call once at startup, after the service has its layers.
///
/// `plugin_specs` are the commands active plugins contributed. Their metadata
/// is already registered by `PluginService`; this only adds the keymap
/// entries, each one carrying its command id in [`PluginCommand`], because a
/// plugin's action types are unknowable to the host.
pub fn install(cx: &mut App, service: &CommandService, plugin_specs: &[PluginCommandSpec]) {
    let specs = core_commands();
    for s in &specs {
        service.register(s.contribution());
    }
    let mut bindings = Vec::new();
    for s in &specs {
        let resolved = service.keystrokes_for(&s.id);
        let mut usable = 0;
        for keys in &resolved {
            match s.binding(keys) {
                Some(b) => {
                    bindings.push(b);
                    usable += 1;
                }
                None => tracing::warn!(command = %s.id, keys, "invalid keystroke ignored"),
            }
        }
        // An override that left the command with no working key falls back
        // to the defaults: no mouse-only features, even under bad config.
        if usable == 0 && !resolved.is_empty() && !s.default_keystrokes.is_empty() {
            tracing::warn!(command = %s.id, "no usable override keystroke; using defaults");
            bindings.extend(s.default_keystrokes.iter().filter_map(|k| s.binding(k)));
        }
    }
    bindings.extend(plugin_bindings(service, plugin_specs));
    cx.bind_keys(bindings);
}

/// One `PluginCommand { id }` binding per usable plugin keystroke, resolved
/// against the same override layers as core commands.
fn plugin_bindings(service: &CommandService, specs: &[PluginCommandSpec]) -> Vec<KeyBinding> {
    let mut bindings = Vec::new();
    for spec in specs {
        let resolved = service.keystrokes_for(&spec.id);
        let mut usable = 0;
        for keys in &resolved {
            if !keys.split_whitespace().all(is_fireable_keystroke) {
                tracing::warn!(command = %spec.id, keys, "invalid plugin keystroke ignored");
                continue;
            }
            bindings.push(KeyBinding::new(
                keys,
                PluginCommand::new(spec.id.as_str()),
                Some(tempr_plugin::COMMAND_CONTEXT),
            ));
            usable += 1;
        }
        // An override that left the command with no working key falls back to
        // its defaults, exactly like a core command.
        if usable == 0 && !resolved.is_empty() && !spec.default_keystrokes.is_empty() {
            tracing::warn!(command = %spec.id, "no usable plugin keystroke; using defaults");
            for keys in &spec.default_keystrokes {
                if keys.split_whitespace().all(is_fireable_keystroke) {
                    bindings.push(KeyBinding::new(
                        keys,
                        PluginCommand::new(spec.id.as_str()),
                        Some(tempr_plugin::COMMAND_CONTEXT),
                    ));
                }
            }
        }
    }
    bindings
}

/// Look a command up in the catalog.
pub fn find(id: &CommandId) -> Option<CommandSpec> {
    core_commands().into_iter().find(|s| &s.id == id)
}

/// Dispatch `id` as a GPUI action into `window` (as if its keybinding had
/// been pressed) and record the execution on the service. Returns `false`
/// for an unknown id or one no focused element currently handles — nothing
/// is recorded then. GPUI defers the dispatch against the focus at *call*
/// time, so call this before moving focus elsewhere.
pub fn dispatch(
    id: &CommandId,
    service: &Arc<CommandService>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(spec) = find(id) else {
        return false;
    };
    let action = spec.action();
    // `Window::is_action_available` only sees node listeners on the focus
    // path; global `cx.on_action` handlers (Quit) live on the App.
    if !window.is_action_available(&*action, cx) && !cx.is_action_available(&*action) {
        return false;
    }
    window.dispatch_action(action, cx);
    service.record_executed(id.clone());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_gpui_action_names_and_unique() {
        let specs = core_commands();
        let mut ids: Vec<&str> = specs.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"main_window::RunQuery"));
        assert!(ids.contains(&"input::Submit"));
        assert!(ids.contains(&"palette::Dismiss"));
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "duplicate command ids");
    }

    #[test]
    fn palette_navigation_and_toggle_are_hidden_from_search() {
        let hidden: Vec<String> = core_commands()
            .iter()
            .filter(|s| s.hidden)
            .map(|s| s.id.to_string())
            .collect();
        for id in [
            "main_window::TogglePalette",
            "palette::Dismiss",
            "palette::SelectNext",
            "palette::SelectPrev",
            "input::Submit",
        ] {
            assert!(hidden.iter().any(|h| h == id), "{id} must be hidden");
        }
        // Everything searchable must be reachable from the editor / main window.
        for s in core_commands().iter().filter(|s| !s.hidden) {
            assert!(
                s.context != IN && s.context != PAL,
                "{} is searchable but only handled inside the palette",
                s.id
            );
        }
    }

    #[test]
    fn every_command_has_a_default_keystroke() {
        for s in core_commands() {
            assert!(
                !s.default_keystrokes.is_empty(),
                "{} has no default keybinding (no mouse-only features)",
                s.id
            );
        }
    }

    #[test]
    fn actions_round_trip_to_their_ids() {
        for s in core_commands() {
            assert_eq!(s.action().name(), s.id.as_str());
        }
    }

    #[test]
    fn completion_commands_are_hidden_and_scoped_to_the_open_popup() {
        let specs = core_commands();
        let completion: Vec<&CommandSpec> = specs
            .iter()
            .filter(|s| s.id.as_str().starts_with("completion::"))
            .collect();
        assert_eq!(completion.len(), 4, "next, prev, accept, dismiss");
        for s in completion {
            assert!(s.hidden, "{} must not appear in palette search", s.id);
            assert_eq!(
                s.context,
                Some(completion::BINDING_CONTEXT),
                "{} must only fire while the popup is open",
                s.id
            );
        }
        for s in specs
            .iter()
            .filter(|s| s.context == Some(completion::BINDING_CONTEXT))
        {
            assert!(
                s.id.as_str().starts_with("completion::"),
                "{} uses the popup context but is not a completion command",
                s.id
            );
        }
    }

    #[test]
    fn completion_bindings_come_after_editor_and_window_bindings() {
        let specs = core_commands();
        let mut shared = 0;
        for (completion_index, completion) in
            specs.iter().enumerate().filter(|(_, s)| s.context == COMPL)
        {
            for (earlier_index, earlier) in specs
                .iter()
                .enumerate()
                .filter(|(_, s)| s.context == ED || s.context == MW)
            {
                for key in completion.default_keystrokes {
                    if earlier.default_keystrokes.contains(key) {
                        shared += 1;
                        assert!(
                            completion_index > earlier_index,
                            "{} ({key}) is shadowed by the earlier {}",
                            completion.id,
                            earlier.id
                        );
                    }
                }
            }
        }
        assert!(shared > 0, "the audit must actually find shared keys");
    }

    #[test]
    fn intelligence_and_schema_commands_are_reachable_by_key() {
        for id in [
            "editor::TriggerCompletion",
            "editor::Hover",
            "editor::NextDiagnostic",
            "editor::PrevDiagnostic",
            "schema::Refresh",
            "schema::RefreshIncremental",
            "schema::RefreshAllSchemas",
        ] {
            let spec = find(&CommandId::from(id)).unwrap_or_else(|| panic!("{id} missing"));
            assert!(!spec.hidden, "{id} must be palette-searchable");
            assert!(!spec.default_keystrokes.is_empty(), "{id} needs a key");
        }
    }

    #[test]
    fn invalid_keystrokes_are_rejected_without_panicking() {
        let run = find(&CommandId::from("main_window::RunQuery")).unwrap();
        assert!(run.binding("ctrl-enter").is_some());
        assert!(run.binding("ctrl-k ctrl-r").is_some(), "chords");
        assert!(run.binding("").is_none());
        assert!(run.binding("   ").is_none());
        assert!(
            run.binding("ctrl+enter").is_none(),
            "'+' is not a modifier separator"
        );
        assert!(run.binding("ctrl-").is_none(), "empty key");
        assert!(run.binding("f5").is_some());
        assert!(run.binding("ctrl-shift-p").is_some());
        assert!(run.binding("é").is_some(), "any single character key");
    }
}
