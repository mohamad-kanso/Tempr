# Phase 4 stage 2 — themes: implementation plan

> Spec: [§6 Theme system](../specs/2026-11-18-phase4-extensibility-polish-design.md). Branch: `feat/ph4-themes`.
> Exit criterion (spec §14, stage 2): a light/dark switch repaints every component and no `theme::` palette const is left.
> Process: this plan lands first as its own docs PR (as #34 did for stage 1); code follows on `feat/ph4-themes` only after approval.

## Corrections to the spec, found while planning

1. **`highlight: [[u32; 3]; COUNT]` is a typo.** Colours are `0xRRGGBB` `u32` (§6.1 prose), so the field is `[u32; HighlightKind::COUNT]`, one foreground per capture.
2. **`ThemeData` cannot size `highlight` by `HighlightKind::COUNT` where §2 puts it.** `ThemeData` lives in `tempr_plugin::theme`, but `HighlightKind` lives in `tempr_editor`, and `crates/tempr/tests/architecture.rs` (D40) gives `tempr_plugin` only `tempr_domain`, `tempr_events`, `tempr_db`. Fix, mirroring stage 1's `CompletionItem` move (D34): move `HighlightKind` (plus `COUNT` and `ALL`) to `tempr_domain::highlight`; `tempr_editor` re-exports it so existing imports keep compiling. No new `tempr_plugin → tempr_editor` edge. → new decision (D41).
3. **Persisting the choice is I/O plus logic, so neither belongs in a view (D6, "no blocking the UI thread").** Resolution and write-back live in a `ThemeService` in `tempr_services`; the UI reads a GPUI global and dispatches `theme::CycleTheme`. Same shape as D23/D24 for keybindings. → D42.
4. **Preserving the user's `settings.toml`.** Write-back must keep `[keybindings]` and comments. The workspace depends only on `toml` 0.8; `toml_edit` is already in the tree through it, so adding it as a direct dependency of `tempr_workspace` adds nothing new to the build. → D43 (new dependency).
5. **Plugin API.** `register_theme` extends the surface, so `PLUGIN_API_VERSION` goes `(0, 1)` → `(0, 2)`. The compatibility check compares major only (`tempr_plugin/src/lib.rs:104`), so existing manifests declaring `(0, 1)` still load. Documented in docs/08 under D31's `0.x` policy.

## Facts established

- 65 `theme::` call sites in 5 files: `main_window.rs`, `components/{result_grid,palette,editor_view,input}.rs`.
- Highlight colour is looked up at paint time in `EditorView::runs_for_line`; only the capture *kinds* are cached. No shaped line or run caches a colour, so a refresh repaints correctly. A test still asserts it.
- Hard-coded text sizes (`px(11.)`…`px(14.)`, `FONT_SIZE`) and `font_family("monospace")` exist in the same files. `ThemeFonts` takes over the editor and input mono family/size and the UI size; the small fixed sizes (status, hints) stay local, not theme data.
- `ctrl-alt-t` is unbound.
- Highlight mapping to preserve exactly: `Number|Boolean → HL_NUMBER`, `FunctionCall|Parameter → HL_FUNCTION`, `Variable|Field|Other → TEXT`.

## Tasks

Each task: failing test first, minimal code, `scripts/capped.sh` for every cargo call, one commit.

### 1. Move `HighlightKind` to `tempr_domain` (→ D41)
- `tempr_domain::highlight::HighlightKind` with `COUNT` and `ALL: [HighlightKind; COUNT]`; `tempr_editor` re-exports it.
- Tests: `COUNT == ALL.len()`; `ALL` contains every variant (exhaustive `match` in the test, so a new variant fails to compile there); `architecture.rs` stays unchanged and green.

### 2. `tempr_plugin::theme` and `register_theme`
- `Appearance`, `ThemeColors`, `ThemeFonts`, `ThemeData`; `parse_accent("#rrggbb")` returning a typed error.
- `PluginContext::register_theme`, duplicate name → `DuplicateRegistration`, `PluginService::themes()` in activation order; bump `PLUGIN_API_VERSION` to `(0, 2)`; update docs/08.
- Tests: duplicate name rejected and the plugin marked `Failed`; themes of a failed plugin are discarded; accent override changes `accent` only; malformed hex errors.

### 3. Builtin themes and the `Theme` global
- `tempr_ui::theme::builtin::{DARK, LIGHT}`; `Theme` global wrapper; `pub fn theme(cx: &App) -> &Theme`.
- **Migration guard first:** a test builds `tempr-dark` and asserts every colour, every highlight mapping and `selection_fill` equal the old consts, before the consts are deleted.
- `tempr-light`: contrast test, body text vs `surface` and `surface_raised` ≥ 4.5:1 (WCAG relative luminance, computed in the test).

### 4. `ThemeService` (resolution + persistence, → D42, D43)
- `resolve(builtin, plugin themes, settings)` → active `ThemeData` plus an optional notice. Unknown name or bad accent hex falls back to `tempr-dark` with one notice (spec §12).
- `[theme] name/accent` read through the existing settings loader; `set_choice` writes through `toml_edit` on a background task, unique temp name + rename (the `save_manifest` race in docs/TODO.md is not repeated).
- Tests: fallback and notice; round trip keeps `[keybindings]` and comments; concurrent writes do not corrupt the file.

### 5. Migrate the call sites and delete the consts
- Replace the 65 uses with `theme(cx)` reads at render time; `selection_fill` derives from the theme; fonts move per the facts above.
- Delete the module consts. Add a guard test that fails if `tempr_ui/src` mentions a removed const or a hex colour literal outside `theme/`.

### 6. `theme::CycleTheme` (ctrl-alt-t)
- Added to `core_commands()` (`MainWindow && !Modal`), the docs/11 command table, and `TEMPR_LIST_COMMANDS` output. Handler: next theme in name order → set the global → `cx.refresh_windows()` → `ThemeService::set_choice`.
- `#[gpui::test]`: cycling changes `cx.global::<Theme>()` and the colour a rendered editor line uses; the choice is persisted; the existing `every_command_has_a_default_keystroke` test still passes.

### 7. Startup wiring
- The binary resolves the theme after plugin activation and before the window opens; the fallback notice surfaces in the status bar on first paint.

### 8. Verify and document
- `cargo fmt --check`, `clippy --workspace --all-targets -D warnings`, **`cargo test --workspace`** (stage 1 ran it; the arch-test PR did not), `cargo deny check`, all via `scripts/capped.sh`.
- Manual (headless harness): launch, `ctrl-alt-t`, screenshot dark vs light, restart keeps the choice.
- Docs in the same PR: PROGRESS (status block, checklist box once accent override is done, session row), PRODUCT feature text, DECISIONS D41–D43, TODO sweep (drop the stage 2 item, add any deferrals), docs/11 theming section, CLAUDE.md "Current phase".

## Out of scope for stage 2
Theme file loading from disk, a theme marketplace (spec §3), per-component overrides, live reload of `settings.toml`.

## Risks
- A missed hard-coded colour shows up only in the light theme; the guard test in task 5 plus the manual dark/light screenshot cover it.
- `refresh_windows` repaints but cannot fix state that cached a colour; the facts above say none does, and task 6's test asserts it.
