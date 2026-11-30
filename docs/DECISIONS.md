# Tempr — Major Decisions Record

> **The WHY ledger, across sessions.** Every MAJOR decision — made by the
> user or by Claude in any session — gets a numbered entry here in the
> same turn it is made, so no future session re-litigates a settled
> question. Fine-grained session choices stay in docs/PROGRESS.md's
> decisions log; when a log row records a major decision it links here
> (`→ D<n>`) instead of restating the rationale.
>
> **Major means any of**: changes the architecture, stack or a pattern
> rule (incl. new dependencies) · changes business rules or user-facing
> behavior · deviates from the blueprint or the design export · closes a
> PRODUCT.md open decision · an explicit user directive.
> Before overturning an entry, read it — then supersede it with a new
> entry carrying `Supersedes: D<n>` (never edit history). The ONE allowed
> edit to an old entry: add a `**Superseded by**: D<m>` line under its
> title, so a reader landing on it is redirected forward.

## Index

| # | Date | Decision | By |
|---|------|----------|----|
| D1 | 2026-07-13 | GPUI as sole UI framework — no egui, Qt, Electron, Tauri, iced | User (setup) |
| D2 | 2026-07-13 | Rust-only for app and v1 plugins — no FFI, no other languages | User (setup) |
| D3 | 2026-07-13 | Custom SQL editor — never embed Monaco, CodeMirror, or Scintilla | User (setup) |
| D4 | 2026-07-13 | PostgreSQL first via driver abstraction (other engines post-v1) | User (setup) |
| D5 | 2026-07-13 | Workspace-first scope model — everything scoped to a workspace directory | User (setup) |
| D6 | 2026-07-13 | Service-oriented architecture — no business logic in UI components | User (setup) |
| D7 | 2026-07-13 | Internal event bus for inter-service communication | User (setup) |
| D8 | 2026-07-13 | Plugin-extensible everything from day one; core features are static plugins | User (setup) |
| D9 | 2026-07-13 | Internal semantic engine, not external LSP — in-process, no process-boundary latency | User (setup) |
| D10 | 2026-07-13 | Capability-gated roadmap phases over date-based milestones | User (setup) |
| D11 | 2026-07-13 | Lorekeeper living-docs system adopted; PRODUCT/PROGRESS/TODO/DECISIONS bootstrapped | User + Claude |
| D12 | 2026-07-13 | MIT license chosen as working default — closes OD#2 | Claude (Phase 0) |
| D13 | 2026-07-13 | PR review-based development workflow — branch → PR → /code-review → user approval → merge | User |
| D14 | 2026-07-13 | GPUI dependency via upstream git pin (no fork) — `rev = "<sha>"`, updated deliberately | User |
| D15 | 2026-07-13 | No direct commits to main ever — all work via branch → PR → review → merge, no exceptions | User |
| D16 | 2026-08-17 | GPUI dependency is `gpui` + `gpui_platform` at one rev; Apache-2.0 Zed crates only, no GPL `ui`/`theme`/`markdown`/`editor` | Claude (Phase 1) |
| D17 | 2026-09-03 | GPUI pinned to Zed `main` `ed8d600` with floor `ac5af8b9` (zlog/ztracing relicense); `gpui_tokio` adopted; `cargo deny check licenses` is the enforcement gate; toolchain `1.97.1` | Claude (Phase 1) |
| D18 | 2026-09-03 | Small pure-Rust utility crates are adopted without an RFC when already in the graph: `unicode-segmentation` (grapheme cursor motion), `percent-encoding` (URL userinfo decoding), `url` promoted to a runtime dep | Claude (Phase 1) |
| D19 | 2026-09-03 | Connection pooling = `deadpool` (core, `managed`) over `Box<dyn DriverConnection>` in `ConnectionService`; user pool (max 8) + dedicated 1-slot metadata pool; `deadpool-postgres` dropped | Claude (Phase 1) |
| D20 | 2026-09-03 | PostgreSQL TLS via rustls (`tokio-postgres-rustls`, `ring` provider, platform roots from `rustls-native-certs`); `TlsMode` on `Connection` with libpq `sslmode` semantics, default `prefer`; `verify-ca` treated as `verify-full` | Claude (Phase 1) |
| D21 | 2026-09-03 | Editor buffer = `ropey` 1.x rope in new `tempr_editor` crate; public API is byte-offset based (ropey char indices never leak); `edit` is a validated, atomic batch returning `Result`; `Buffer` is a pure model (no event bus) | Claude (Phase 2) |
| D22 | 2026-09-03 | SQL grammar = `tree-sitter-sequel` (DerekStride, MIT) on `tree-sitter` 0.25; `Buffer` records `InputEdit`s eagerly but re-parses **lazily** on read, so `edit` stays sub-ms on any document size | Claude (Phase 2) |
| D23 | 2026-09-05 | Commands = GPUI action types in one typed catalog (`tempr_ui::commands`); `CommandService` owns metadata + layered keybindings (defaults ← `~/.config/tempr/settings.toml` ← `workspace.toml` `[keybindings]`, command → keystrokes, empty = unbind); palette = `Input` + `uniform_list` over in-house fuzzy search; execution stays in the UI, service records `CommandExecuted` | Claude (Phase 2) |
| D24 | 2026-09-07 | Workspace keybinding layer is applied at startup from a `workspace.toml` discovered by path (`TEMPR_WORKSPACE`, else the current directory) — ahead of workspace open; sync `parse_manifest`/`load_manifest_from` sit beside the async `Storage` trait for pre-runtime callers | Claude (Phase 2 exit) |
| D25 | 2026-09-08 | Schema object identity is derived (UUIDv5 over connection id + kind + native id), not random | Claude (Phase 3 stage 2) |
| D26 | 2026-09-08 | Incremental refresh diffs an `(oid, xmin)` sweep against cached fingerprints, re-introspecting per touched schema | Claude (Phase 3 stage 2) |
| D27 | 2026-09-08 | Catalog cache format (`.tcat`) is bincode 2.x behind a versioned header (magic, version, flags, content hash); any mismatch discards and re-introspects rather than erroring | Claude (Phase 3 stage 2) |
| D28 | 2026-09-09 | Catalog cache body codec switched from bincode to postcard (`CATALOG_FORMAT_VERSION` bumped to 2); everything else about the `.tcat` design is unchanged | Claude (Phase 3 stage 2) |
| D29 | 2026-09-11 | Nested scroll containers set `restrict_scroll_to_axis` so a one-axis wrapper never hijacks the other axis' wheel; `ResultGrid` container + rows are the reference (11-gpui.md hard rule 6) | Claude (`fix/todo-scroll-direction`) |
| D30 | 2026-10-23 | Catalog records the connected database (`SchemaObjectKind::Database`, `CATALOG_FORMAT_VERSION` 3); the `DATABASE_URL` stand-in derives a stable `ConnectionId` (UUIDv5, password excluded) so offline restarts find the cache | Claude (Phase 3 exit sweep) |
| D31 | 2026-11-18 | Plugin API is versioned from its first release and stays `0.x` until the user explicitly declares it ready; `1.0` is not a Phase 4 exit consequence. Then backward-compatible within a major. No registry, no dynamic loading in v1 | User directive |
| D32 | 2026-11-18 | Windows packaging artifact is an MSI installer, not a bare `.exe` | User |
| D33 | 2026-11-19 | Plugins are static crates that depend on `tempr_plugin` only — never on `tempr_services`/`tempr_ui` | Claude (Phase 4 stage 1) |
| D34 | 2026-11-19 | Completion item types live in `tempr_domain`; `CompletionRequest` stays in `tempr_intel` | Claude (Phase 4 stage 1) |
| D35 | 2026-11-19 | One payload action `PluginCommand { id }` plus a host-built `CommandContext` carries every plugin command | Claude (Phase 4 stage 1) |
| D36 | 2026-11-19 | Panels are a `Panel` trait, not a closure returning an element | Claude (Phase 4 stage 1) |
| D37 | 2026-11-19 | `ResultRenderer::render_cell` returns `AnyElement`; the chain is fixed at grid construction and NULL never reaches a plugin | Claude (Phase 4 stage 1) |
| D38 | 2026-11-19 | Plugin activation is ordered, atomic and panic-isolated; services are wired to the registries after activation, not in constructors | Claude (Phase 4 stage 1) |
| D39 | 2026-11-19 | Every build/test/run in this project executes under a 4 GB memory cap | User directive |
| D40 | 2026-11-20 | Layer rules are enforced by an allowlist test over `cargo metadata` (new dev-dependency `cargo_metadata`) | Claude (user-approved next step) |
| D41 | 2026-11-30 | `HighlightKind` moves to `tempr_domain` so a theme can size its colour table without a `tempr_plugin → tempr_editor` edge | Claude (Phase 4 stage 2) |
| D42 | 2026-12-01 | Theme resolution and write-back live in `ThemeService` (`tempr_services`), not in a view; the UI reads a GPUI global | Claude (Phase 4 stage 2) |
| D43 | 2026-12-01 | `toml_edit` 0.22 becomes a direct dependency of `tempr_workspace` for comment-preserving `settings.toml` write-back | Claude (Phase 4 stage 2) |

---

## D1 — GPUI as sole UI framework (2026-07-13)

**By**: User (setup).
**Decision**: Use GPUI (from the Zed project) as the sole UI framework. No egui, no Qt, no Electron/Tauri, no iced.
**Why**: GPUI delivers GPU-accelerated retained-mode rendering, deep theming, and virtualized list performance at a level the alternatives cannot match while staying in pure Rust. egui lacks theming depth; Qt introduces C++ FFI; Electron violates the performance pillar; iced's virtualized list widgets were insufficiently mature at evaluation time. Full rationale in docs/adr/0001-gpui-for-ui.md.
**Consequences**: GPUI is a bleeding-edge dependency tied to Zed's development cadence — API changes can be breaking. A custom component layer must wrap all GPUI usage to absorb churn. Mitigate by pinning to a specific revision (resolve Open Decision #5 before Phase 0).

---

## D2 — Rust-only constraint (2026-07-13)

**By**: User (setup).
**Decision**: Tempr is written entirely in Rust. No other languages for the application or v1 plugins. No FFI boundaries in UI code.
**Why**: Single toolchain, no GC pauses, no FFI unsoundness risk, direct GPU access. A mixed-language project would complicate GPUI integration and introduce runtime overhead inconsistent with the performance pillar. Full rationale in docs/adr/0002-rust-only.md.
**Consequences**: Plugin authors must write Rust crates at v1. WASM plugins (post-v1) would relax this for plugin authors without changing the core. No JavaScript, Python, or C bindings in v1.

---

## D3 — Custom SQL editor, no embedded editors (2026-07-13)

**By**: User (setup).
**Decision**: Build a custom SQL editor (rope buffer + tree-sitter + custom rendering). Never embed Monaco, CodeMirror, Scintilla, or any web-based or C++ editor component.
**Why**: Embedded editors introduce web views (Monaco/CodeMirror) or C++ FFI (Scintilla), violating the native/Rust-only pillars. A custom editor built on GPUI is the only path to seamless integration with the semantic engine, command palette, and keyboard-first UX. Full rationale in docs/adr/0003-custom-sql-editor.md.
**Consequences**: Significant Phase 2 investment. The rope buffer, tree-sitter integration, and statement detector must be built from scratch.

---

## D4 — PostgreSQL first via driver abstraction (2026-07-13)

**By**: User (setup).
**Decision**: Support PostgreSQL as the first and only database at v1. All driver code is written behind a `DatabaseDriver` trait abstraction so additional engines (MySQL, SQLite) can be added post-v1 without restructuring the execution pipeline.
**Why**: Focusing on one engine allows deep, high-quality integration rather than shallow multi-engine support. The trait abstraction ensures the architecture stays clean for future engines. Full rationale in docs/adr/0004-postgresql-first.md.
**Consequences**: v1 is PostgreSQL-only. The driver trait must be designed carefully in Phase 1 to avoid PostgreSQL-isms leaking into the interface.

---

## D5 — Workspace-first scope model (2026-07-13)

**By**: User (setup).
**Decision**: Everything in Tempr is scoped to a workspace directory. A workspace contains connection configs, query files, settings, and history. The workspace directory is the unit of collaboration and persistence.
**Why**: Workspace-first enables reproducible, version-controllable database work environments. It is the natural model for developers who already work directory-first in their editors. Full rationale in docs/adr/0005-workspace-first.md.
**Consequences**: No global state that outlives a workspace (except application-level preferences). Opening the app without a workspace shows a workspace picker, not a blank slate.

---

## D6 — Service-oriented architecture (2026-07-13)

**By**: User (setup).
**Decision**: No business logic in UI components. Views call services; services contain logic; services publish events; views subscribe to events. This separation is absolute — it is a product invariant.
**Why**: Service-oriented architecture enables independent testing of business logic, clean service substitution (e.g., mock drivers in tests), and clear ownership boundaries. It also enables the plugin system to extend services without touching views. Full rationale in docs/adr/0006-service-oriented-architecture.md.
**Consequences**: UI components are thin. A view that needs data calls a service and awaits an event, never computes the answer itself. More files and indirection in exchange for testability and extensibility.

---

## D7 — Internal event bus for inter-service communication (2026-07-13)

**By**: User (setup).
**Decision**: Services communicate via a typed internal event bus. Services publish events; other services and views subscribe. Direct service-to-service calls are permitted only for synchronous, non-I/O operations.
**Why**: An event bus decouples producers from consumers, enabling plugin services to subscribe to core events without the core knowing about plugins. It also provides a natural boundary for async fan-out. Full rationale in docs/adr/0007-internal-event-bus.md.
**Consequences**: Event types must be kept stable as the plugin API matures. The event taxonomy (docs/06-event-system.md) is a contract surface.

---

## D8 — Plugin-extensible everything from day one (2026-07-13)

**By**: User (setup).
**Decision**: The plugin system is built alongside core features, not after. Core features (result formatters, export commands, completion providers) are implemented as static plugins using the same public API, ensuring the API is battle-tested. Plugins register capabilities with the host; they never receive direct access to the service registry.
**Why**: A plugin API designed after the fact reflects convenience rather than real capability. By dogfooding the plugin API with core features, v1 ships with a verified, battle-hardened extension surface. Full rationale in docs/adr/0008-plugin-system.md.
**Consequences**: Phase 0 must define the plugin registration interface even before any core feature is implemented. Phase 4 is about stabilizing and documenting an API that has been in use since Phase 1, not inventing a new one.

---

## D9 — Internal semantic engine, not external LSP (2026-07-13)

**By**: User (setup).
**Decision**: Build an internal SQL semantic engine that runs in-process. Use LSP concepts (requests, capabilities) as internal API shapes for familiarity, but do not use the LSP protocol or spawn a separate language server process.
**Why**: The process boundary of an external LSP adds latency on every keystroke, blocks direct access to the workspace's catalog cache, and limits features to what the protocol supports. The < 5 ms completion budget is unachievable with a protocol hop. The SQL LSP ecosystem (sqls, postgres_lsp) is immature compared to what Tempr needs. Full rationale in docs/adr/0009-internal-semantic-engine-not-lsp.md.
**Consequences**: No ecosystem reuse from the SQL LSP world. The semantic engine (docs/12-sql-intelligence.md) must be built from scratch, including the catalog cache, completion ranker, and semantic analyzer. This is Phase 3 scope.

---

## D10 — Capability-gated roadmap over date-based milestones (2026-07-13)

**By**: User (setup).
**Decision**: Phases are completed when exit criteria are verifiably met, not when a calendar date arrives. No phase N+1 work begins until phase N's exit criteria pass. Full rationale and phase definitions live in docs/16-roadmap.md.
**Why**: Date-based milestones produce scope cuts and ship bugs. Native infrastructure (GPUI, rope buffers, tree-sitter, async driver stack) has real subsystem dependencies that a Gantt chart cannot predict. Capability gates produce reliable results at the cost of schedule uncertainty. Full rationale in docs/16-roadmap.md §Design Rationale.
**Consequences**: Phases can pause on hard blockers without pretending they don't exist. Quarterly reviews adjust future phases without retroactively relaxing exit criteria.

---

## D11 — Lorekeeper living-docs system adopted (2026-07-13)

**By**: User + Claude.
**Decision**: The lorekeeper living-docs system is adopted for this project. PRODUCT.md, PROGRESS.md, TODO.md, and DECISIONS.md are the four living docs; CLAUDE.md carries the operating contract and update rules. All four are updated in the same turn as the work they reflect.
**Why**: The project was in architecture/documentation phase with rich docs (16 architecture docs, 9 ADRs) but no session-to-session continuity system. Lorekeeper provides cold-start capability, prevents re-litigating settled decisions, and keeps docs honest against the code.
**Consequences**: Every session starts with the PROGRESS status block. Every major decision gets a DECISIONS.md entry. New ideas go to TODO immediately, never left in conversation.

---

## D12 — MIT license chosen as working default (2026-07-13)

**By**: Claude (Phase 0 CI requirement).
**Decision**: `license = "MIT"` set in `[workspace.package]` and inherited by all crates via `license.workspace = true`. OD#2 is closed.
**Why**: `cargo deny check` requires a license field on all workspace crates. MIT is permissive, compatible with all current dependencies, does not restrict plugin authors, and can be superseded before any public release if a copyleft strategy is preferred. Choosing MIT now unblocks CI without foreclosing the AGPL option — a superseding ADR can change it before the repo goes public.
**Consequences**: MIT is the legal default until explicitly superseded. Any license change before public release requires a new DECISIONS.md entry (D13+) and updating `Cargo.toml`. If the project goes AGPL, the entire commit history will carry the MIT header for early commits — inform legal if this matters.

---

## D13 — PR review-based development workflow (2026-07-13)

**Superseded by**: D15.

**By**: User.
**Decision**: All feature-level work (Phase checklist items) follows: `feature-dev` skill → `git checkout -b feat/ph<N>-<slug>` → implement → `/code-review` → `gh pr create` → user approves → `gh pr merge`. No direct pushes to `main`. Enforced locally by `.github/hooks/pre-push` (installed via `scripts/setup.sh`). Branch prefixes: `feat/ph<N>-*`, `fix/*`, `docs/*`, `chore/*`.
**Why**: Agents working directly on `main` bypass review. A lightweight push-gate plus a CLAUDE.md hard rule ensures both human and agent work goes through review before landing. Approach A (CLAUDE.md rule + local git hook) chosen over heavier Claude Code PreToolUse hooks for simplicity.
**Consequences**: Every feature branch requires a PR and a `/code-review` pass before merge. Trivial one-line doc corrections in the same session may still land directly — use judgment. GitHub server-side branch protection is optional at this stage.

---

## D14 — GPUI dependency via upstream git pin (2026-07-13)

**By**: User.
**Decision**: Depend on GPUI from the upstream `zed-industries/zed` monorepo pinned to a specific commit SHA (`rev = "<sha>"`). No fork. Rev is updated deliberately when new GPUI APIs are needed. Closes OD#5.
**Why**: A fork doesn't eliminate the need to track upstream — GPUI is in active development and improvements are needed — it just adds a rebase burden on top. The custom component layer committed in D1 already provides the right abstraction to absorb API churn without forking. Deliberate rev bumps give controlled upgrade cadence without fork maintenance overhead.
**Consequences**: Phase 1 adds `gpui = { git = "https://github.com/zed-industries/zed", rev = "<sha>" }` to the workspace Cargo.toml. The pinned SHA is updated intentionally, not on every Zed release. No fork to maintain. If a patch is ever needed that upstream won't accept, reconsider with a superseding entry.

---

## D15 — No direct commits to main, ever (2026-07-13)

**By**: User.
**Supersedes**: D13.
**Decision**: All work — feature, fix, docs, chore — must go through a branch → PR → `/code-review` → user approval → merge workflow. No direct commits to main under any circumstances. The D13 "trivial doc correction" judgment exception is eliminated.
**Why**: Claude committed docs changes directly to main (OD#5 resolution), citing the judgment exception in D13. That exception is too wide and defeats the point of branch protection. A bright-line rule with no exceptions removes the rationalization surface.
**Consequences**: Even single-line doc fixes go on a branch and through a PR. More process overhead for trivial changes; the tradeoff is an unambiguous rule that cannot be argued around.

---

## D16 — GPUI dependency surface and Zed crate licensing (2026-08-17)

**By**: Claude (Phase 1, from a verified read of a local `zed-industries/zed` clone — gpui `0.2.2`).
**Refines**: D14 (git pin, no fork — unchanged).
**Decision**:
1. Tempr depends on **two** Zed crates, pinned to the **same** rev: `gpui` (framework) and `gpui_platform` (platform entry point). Upstream split the crate; the app bootstraps via `gpui_platform::application()`, never `gpui::Application::new()`.
2. Tempr uses **Apache-2.0 Zed crates only** — `gpui`, `gpui_platform`, and the `gpui_macos`/`gpui_linux`/`gpui_windows`/`gpui_web`/`gpui_wgpu` backends. `crates/ui` (component library), `crates/theme`, `crates/markdown`, and `crates/editor` are **GPL-3.0** and must never be depended on.
3. GPUI's own executor (`cx.background_spawn` / `cx.spawn` / `Task<R>`) is the UI-side async model. Tokio DB work reaches the UI through a tokio↔GPUI bridge (`gpui_tokio` if its license permits, otherwise a Tempr reimplementation).
4. `gpui-component` (longbridge) is not adopted — it conflicts with the custom-component mandate in D1. Adopting it would need an RFC.

**Why**: Tempr is MIT (D12). Linking GPL-3.0 crates would force Tempr to become GPL, which contradicts D12 and the plugin-author-friendly stance in D8. The split into `gpui` + `gpui_platform` is a hard build fact — a single-crate dependency will not compile a window open. Zed's async model is its own scheduler, not tokio, so the DB layer (`tokio-postgres`, `deadpool-postgres`) cannot simply be awaited inside a view; the bridge is mandatory and is better documented before Phase 1 UI work than discovered mid-implementation.

**Consequences**: Every component in the [11 — GPUI](11-gpui.md) catalog is Tempr-authored — there is no shortcut via `crates/ui`, and theming must be built from scratch (no `cx.theme()`). Text input is hand-rolled from `crates/gpui/examples/input.rs` as the reference. `cargo deny` must allow Apache-2.0 git sources including the transitive `zed-font-kit` fork on macOS. Zed pins toolchain `1.95.0`/`edition 2024`; Tempr must add a matching `rust-toolchain.toml` before the GPUI dependency lands. Any future need for a GPL Zed crate requires an RFC plus a superseding entry (and likely a license change to Tempr itself).

---

## D17 — GPUI pin rev, license gate, and tokio bridge (2026-09-03)

**By**: Claude (Phase 1, from `cargo deny check licenses` against the fetched graph and the upstream commit history).
**Refines**: D14 (git pin, no fork), D16 (Apache-2.0 crates only).
**Decision**:
1. `gpui`, `gpui_platform` and `gpui_tokio` are pinned to Zed `main` rev `ed8d6004648e4e38a6879d9c80ac4406ad3d7266` (2026-09-03). Any future pin must be **≥ `ac5af8b9e1ea3f7922fbabefe409c05b8766135c`** (2026-09-01, "Relicense zlog, ztracing, and ztracing_macro under Apache-2.0"). No Zed release tag up to and including v1.18.0 satisfies this.
2. `cargo deny check licenses` is the mechanical gate for D16: the `[licenses].allow` list is permissive-only (MIT, Apache-2.0, BSD, ISC, MPL-2.0, Unicode-3.0, Zlib, CC0-1.0, bzip2-1.0.6, NCSA). No `GPL-*` is ever added. `[sources]` allows only the `zed-industries` GitHub org for git dependencies.
3. `gpui_tokio` (Apache-2.0, verified at the pinned rev) is the tokio↔GPUI bridge. Application code reaches it only through `tempr_ui::gpui_compat::spawn_tokio`.
4. `rust-toolchain.toml` pins `1.97.1` (Zed `main`'s pin at this rev) with the minimal profile plus `rustfmt`/`clippy`. It is bumped together with the gpui rev.

**Why**: At tag v1.9.0 the gpui dependency tree contained three first-party Zed crates declared `GPL-3.0-or-later` (`zlog` ← `ztracing` ← `sum_tree` ← `gpui`). Linking them would have made Tempr GPL, contradicting D12/D16, and the release tags — the "reviewed, stable" pin points D14 prefers — all predate the fix. A `main` rev after the relicense is the only option that is both buildable and license-clean. Reading manifests by hand missed this (D16 was written from a source survey); only the full-graph tool catches transitive declarations, so it becomes the gate rather than manual review.

**Consequences**: The pin is a `main` snapshot, so bumps need a `cargo deny check` before merge, every time. CI fails on any new copyleft crate anywhere in the graph. The Linux CI job installs gpui's system libraries (xkbcommon, wayland, fontconfig, freetype, x11-xcb, vulkan headers); macOS/Windows runners are a TODO. `.cargo/config.toml` sets `net.git-fetch-with-cli = true` because libgit2 fetched the Zed repo at ~3 MB per 10 min on this network.

---

## D18 — Utility dependencies for the UI shell (2026-09-03)

**By**: Claude (Phase 1, code review follow-up).
**Decision**: Adopt `unicode-segmentation` (grapheme-cluster boundaries for `Input` cursor motion), `percent-encoding` (decoding `DATABASE_URL` userinfo/path), and promote `url` from dev- to runtime dependency. Rule going forward: a pure-Rust, permissively licensed utility crate that is *already in the dependency graph* (here: all three arrive via gpui or tokio-postgres) may be added with a PROGRESS decisions-log row only; a crate that is **new to the graph** still needs a DECISIONS entry naming its license and why no existing dependency covers it.
**Why**: CLAUDE.md classifies "new dependency" as MAJOR. Applying a full entry to every hashing/parsing helper would bury the record in noise, while skipping it silently violates the rule. The "already in the graph" test keeps `cargo deny` as the sole license gate (D17) and adds zero new supply-chain surface.
**Consequences**: `unicode-segmentation` is the canonical grapheme library (no `unicode-width`/ICU alternatives without superseding this). `percent-encoding` decoding is applied wherever a `url::Url` component becomes a credential or identifier. This entry is the precedent for future "already in graph" additions.

---

## D19 — Driver-agnostic connection pooling with `deadpool` (2026-09-03)

**By**: Claude (Phase 1, implementing the pooling model of docs/09-database-engine.md).
**Decision**: `ConnectionService` pools `Box<dyn DriverConnection>` with the `deadpool` core crate (`managed` feature) through a Tempr `DriverManager` (`create` = `DatabaseDriver::connect`). Each `Connection` gets a **user pool** (`PoolConfig::max_size`, default 8) borrowed by `QueryService`, and a **dedicated metadata slot** (a separate 1-connection pool) borrowed only by `SchemaService`. `connect` warms one user connection eagerly. `deadpool-postgres` is removed from the workspace.
**Why**: `deadpool-postgres` pools `tokio_postgres::Client`, which sits *below* the `DatabaseDriver` abstraction (D4) — using it would make the pool PostgreSQL-specific and bypass the trait. Writing our own pool duplicates well-tested code for no gain; `deadpool`'s manager trait is small, runtime-agnostic, and lets the pool hold the trait object directly. The separate metadata pool is the simplest way to guarantee the "schema refresh never blocks behind a user query" rule without a custom slot scheduler.
**Consequences**: Borrow sites take a `PooledConnection` by value and return `Result<R, DriverError>`; the connection returns to the pool on drop (move it into the future — a closure parameter the future does not capture is returned before the body runs). `DriverConnection::is_closed` (sync, no I/O) is part of the driver trait so `recycle` evicts dead idle connections; an active ping/reconnect-with-backoff is still TODO. Pools have `wait_timeout` (30 s) and `create_timeout` (15 s) via `deadpool::Runtime::Tokio1`, and the PG driver sets a 10 s `connect_timeout`, so nothing parks forever. State and pools live in one `ConnEntry` map under one lock; a `ConnectingGuard` flips an aborted `connect` to `Failed`; a `disconnect` racing a warm-up wins. `ServiceRegistry::stop_all` runs from the GPUI `on_app_quit` hook (`gpui_compat::on_app_quit`), so quitting cancels runs (bounded, concurrent) and drains pools. Pool sizing per connection will come from the workspace connection config (`pool_max_size` in 09-database-engine's `ConnectionConfig`); today `PoolConfig` is service-wide.

---

## D20 — PostgreSQL TLS with rustls and libpq `sslmode` semantics (2026-09-03)

**By**: Claude (Phase 1, closing the last Phase 1 checklist box).
**Decision**:
1. TLS for `tempr_db_postgres` uses **rustls** through `tokio-postgres-rustls` (MIT) with the `ring` crypto provider, and trusts the **platform root store** via `rustls-native-certs`. No OpenSSL / native-tls.
2. The domain `Connection` gains `tls: TlsMode` — `Disable | Prefer | Require | VerifyCa | VerifyFull` — serialised in kebab-case and parsed from libpq spellings (`allow` → `Prefer`). Default is **`Prefer`**. `DATABASE_URL?sslmode=…` and the workspace `ConnectionConfig.tls` field (defaulting when absent) carry it.
3. Semantics follow libpq: `prefer`/`require` encrypt **without** verifying the server certificate (a custom `ServerCertVerifier` accepts any chain but still checks handshake signatures); `verify-ca`/`verify-full` verify chain **and hostname** against the platform roots. Tempr deliberately treats `verify-ca` as `verify-full`: rustls always checks the name, and the weaker mode protects nothing the stronger one does not.
4. The cancel path (`CancelToken::cancel_query`) uses the same connector as the session; `QueryService` bounds each cancel (5 s) because the TLS handshake is not covered by `connect_timeout`.
5. `prefer` keeps libpq's fallback: if the server offers TLS but the handshake fails, the driver logs a warning and reconnects in plaintext. Connectors (`Arc<ClientConfig>`) are built once per process and shared across pooled connections; the platform root store is loaded on a blocking thread.

**Why**: D2 (Rust only) and the no-system-library stance rule out OpenSSL; rustls is the standard pure-Rust stack and `ring` avoids the C toolchain `aws-lc-rs` needs. Platform roots (not a bundled Mozilla set) let corporate CAs and self-signed roots installed on the machine work without Tempr-specific configuration. libpq's mode names are what every PostgreSQL user already knows and what `psql`/connection strings emit, so inventing a Tempr vocabulary would only add translation. Defaulting to `prefer` mirrors libpq and keeps plaintext dev databases working while encrypting whenever the server allows it — the PRODUCT acceptance text since Phase 1.

**Consequences**: `Connection` literals need `tls`; older manifests deserialise with `prefer`. Client certificates, custom CA files (`sslrootcert`) and CRLs are not supported yet — tracked in TODO; until then a self-signed server can only be used with `require`/`prefer` (encrypted, unverified). Integration tests need a TLS-enabled PostgreSQL (`DATABASE_URL_TLS`); the session log records the docker command. New deps: `tokio-postgres-rustls`, `rustls`, `rustls-native-certs`, transitively `ring` — all pass `cargo deny`.

---

## D21 — Rope buffer on `ropey`, byte-offset API (2026-09-03)

**By**: Claude (Phase 2, following the recommendation in docs/10-editor.md "Rope crate choice").
**Decision**:
1. `tempr_editor::Buffer` stores text in a `ropey::Rope` (1.x, MIT/Apache-2.0). Zed's `sum_tree` is not used even though it is already in the dependency graph via gpui.
2. Every public offset is a **UTF-8 byte offset** (`Range<usize>`, `Point.column` in bytes). ropey's char indexing is an implementation detail converted at the boundary; offsets that are not char boundaries are rejected.
3. `Buffer::edit(&[(Range<usize>, &str)]) -> Result<Option<EditId>, EditError>`: ranges are expressed against the current text, validated up front (bounds, boundaries, overlap), applied highest-start-first (ties: longer range first, then later caller entries first), recorded as one undo transaction that is reverted LIFO; `Ok(None)` for a batch that changes nothing, leaving history untouched; on any error the buffer is untouched. The 10-editor sketch returned a bare `EditId`.
4. `Buffer` does not publish `BufferChanged`: it is a pure model with no `EventBus` handle; the owner publishes — this is what 10-editor's data-flow section already required ("The Buffer never publishes events directly"); the stale statements elsewhere in that document were corrected.
6. ropey is built with `default-features = false, features = ["simd"]`: line breaks are `\n` / `\r\n` only, matching what SQL tooling and the grid expect; U+2028, form feed etc. are ordinary characters.
5. The Phase 2 latency criterion is checked by an `#[ignore]`d test (`perf_10mb_insert_delete_under_1ms`) run in release on demand and recorded in PROGRESS, not by a CI benchmark (15-coding-standards: benchmarks are advisory).

**Why**: tree-sitter, `StatementRange`, `str` slicing and the result grid all speak bytes; leaking ropey's char indices would force every caller to convert and invite off-by-one bugs at multibyte characters. A `Result` on `edit` turns caller bugs into errors instead of panics inside a GPUI frame. Keeping the buffer free of the bus keeps it trivially testable and lets one buffer be driven from tests, services, or views alike. `ropey` over `sum_tree`: battle-tested standalone crate with a `str`-chunk API that feeds tree-sitter directly, versus coupling to Zed's internal structures.

**Consequences**: Measured on this machine (release, 10 MB buffer, 200 mid-document insert+delete pairs): **avg 1.73 µs, worst 12.1 µs** — the 1 ms criterion holds with three orders of magnitude to spare. `EditHistory` is unbounded for now (cap/coalescing tracked in TODO). Syntax tree and statement detection attach to `Buffer` in the next tasks; tree-sitter edits will be fed from the same recorded `Change`s.

---

## D22 — tree-sitter grammar and lazy incremental reparse (2026-09-03)

**By**: Claude (Phase 2, box 2 of the checklist).
**Decision**:
1. The SQL grammar is **`tree-sitter-sequel`** 0.3 (DerekStride's `tree-sitter-sql`, MIT; PostgreSQL-flavoured with dollar quoting, `create function` bodies, `explain`, DDL/DML), consumed through the stable `tree-sitter-language` ABI shim; the runtime is **`tree-sitter` 0.25** (the grammar's own dev-dependency line; grammar ABI 14). The alternative `tree-sitter-sql` crate (m-novikov, 0.0.2) is stale.
2. `tempr_editor::SyntaxTree` wraps parser + tree; `Buffer` owns one. Every rope change also calls `tree.edit(InputEdit)` (O(1) bookkeeping, byte + row/column positions computed from the rope) and marks the tree dirty; the **parse runs lazily** on the next read (`syntax()`, `statement_at`, `statement_ranges`, `highlights`) or an explicit `reparse()`. Parsing reads the rope's chunks directly (`parse_with_options`), never a full-text copy.
3. Statement boundaries come from the tree: each `statement`/`transaction`/`block` child of `program` (positively matched by kind), with a directly following `;` folded in; `ERROR` recovery nodes are returned as `StatementKind::Error` so an executor can refuse them; comments and stray `;` are skipped; dollar-quoted bodies and string literals are opaque to the boundary. A block or transaction is one range (inner-statement execution is a TODO). This is the statement detector — no separate hand-written scanner.
4. Syntax highlighting uses Tempr's own `queries/highlights.scm`, derived from the grammar's bundled query with the Lua `%d` classes replaced by `[0-9]` (the Rust binding evaluates `#match?` with the `regex` crate, so the original never matched numbers) and `@spell` dropped; for one node range the last matching pattern wins.
5. `Buffer::new` does not parse; the first tree read performs the full parse, later reads re-parse incrementally.

**Why**: Measured in release on a 10 MB buffer: full parse 2.0–2.7 s; incremental reparse after a one-line edit **1.6 ms** for realistic statement sizes but **~150 ms** for a dump of 180k one-line statements (tree-sitter re-walks the flat sibling list). Running the parse inside `edit` would have turned the rope's 6 µs edit into hundreds of milliseconds on such files and violated the Phase 2 "< 1 ms insert/delete" criterion; deferring it keeps typing cheap and lets the owner decide when (and later, on which thread) to parse. tree-sitter itself is the settled choice (10-editor, ADR-0003); the grammar was picked for PostgreSQL coverage, maintenance, and license.

**Consequences**: Tree readers take `&mut Buffer` (they may parse). A background/incremental-by-viewport parse strategy for pathological dumps is a TODO; so is `SyntaxTree` sharing with the semantic engine (tree-sitter `Tree` is a cheap ref-counted clone). Grammar and runtime versions are bumped together. `cc` compiles the generated `parser.c` at build time — accepted as part of the tree-sitter choice (the parser is generated, not hand-written C), consistent with D2's intent.

---

## D23 — Command catalog, palette, and configurable keybindings (2026-09-05)

**By**: Claude (Phase 2, boxes 4, 5 and 8).
**Decision**:
1. Every user action is a GPUI action type declared with `actions!` and listed exactly once in the typed catalog `tempr_ui::commands::core_commands()` — id (`CommandId` = the GPUI action name, e.g. `main_window::RunQuery`), title, category, key context, default keystrokes, and constructors for the action and its `KeyBinding`. The catalog is the keyboard-only audit: a unit test fails if any command lacks a default keystroke, and `TEMPR_LIST_COMMANDS=1` prints the effective table.
2. `tempr_services::CommandService` owns the *data*: registered `CommandContribution`s and the resolved keybinding map. Keybindings are layered lowest → highest: catalog defaults, user settings (`~/.config/tempr/settings.toml`, `[keybindings]`), workspace (`workspace.toml`, `[keybindings]`, wired when workspace open lands). Format: `"main_window::RunQuery" = ["f5", "ctrl-enter"]`, keystrokes in GPUI syntax (`ctrl-shift-p`, chords space-separated); `[]` unbinds. Invalid keystrokes are skipped with a warning, never a panic.
3. Execution stays in the UI layer: the palette emits the chosen `CommandId`; `MainWindow` builds the typed action from the catalog and dispatches it into the window (same path as a keypress), then calls `CommandService::record_executed`, which publishes `CommandExecuted { id }`.
4. The palette is `Input` + a virtualized list of `CommandService::search` hits; search is the in-house `fuzzy_match` (case-insensitive subsequence; consecutive-run and word-start bonuses, gap penalty; id fallback), no external matcher crate.

**Why**: GPUI actions already give type-safe dispatch, key contexts and bindings; inventing a parallel closure-based command runtime (as 05-services sketched) would duplicate that and drag GPUI types into the service layer (D6 forbids UI in services, and services must stay testable without a window). Keeping metadata + configuration in the service and the typed constructors in the UI splits along the existing crate boundary. `KeyBinding::new` needs a concrete action type, which is why the catalog stores monomorphized constructors rather than building actions by name. Command → keystrokes (not keystroke → command) makes an override replace *that command's* keys without silently stealing another command's key, and matches how users think ("rebind Run Query").

**Consequences**: Plugin commands (08-plugin-api `CommandContribution`) will register through the same service; their actions need a GPUI action type or a generic `PluginCommand { id }` action — decided when plugins land. `05-services.md` CommandService signatures updated to the real ones; `by_keybinding`/`execute` on the service do not exist. Per-character match highlighting in the palette and the workspace settings layer are TODO. The user-facing keybinding format is documented in 07-storage (file) and 11-gpui (catalog).

## D24 — Workspace keybindings load at startup, before workspace open (2026-09-07)

**By**: Claude (Phase 2 exit sweep), on the user's call when the sweep found box 5 unmet.

**Decision**: The binary resolves a `workspace.toml` path at startup — `TEMPR_WORKSPACE` (a workspace directory, or the manifest file itself) when set, otherwise `./workspace.toml` — reads its `[keybindings]` table, and passes it to `CommandService::set_keybinding_layers(vec![user, workspace])`. A missing manifest is the normal case (defaults + user layer only); a corrupt one is non-fatal: defaults are kept, the error is logged and shown once in the status bar, exactly as for `settings.toml`. To serve callers that need the manifest before an async runtime exists, `tempr_workspace::manifest` gains sync `parse_manifest` / `load_manifest_from` next to the async `Storage::load_manifest`; env-var reading stays in the binary, never in a library crate.

**Why**: Phase 2's exit criterion is "keybindings are configurable via the workspace format". Every piece existed — the manifest field, the layering, the tests — except a runtime that ever read a `workspace.toml`, because workspace open (connection list, recents, picker UI) is still parked. Blocking a phase on unrelated UI work, or quietly rewriting the criterion down to the user layer, both misreport where the build stands; loading the file by path satisfies the criterion as written in ~40 lines and is the same code workspace open will call later.

**Consequences**: `Storage` is no longer the only path to a manifest — the sync helpers are documented as the pre-runtime exception and must stay read-only (writes remain atomic through `Storage::save_manifest`). Layers are still resolved once at startup: editing `workspace.toml` or `settings.toml` needs a restart until live rebind lands (TODO). When workspace open arrives it replaces the path resolution, not the layering, and `TEMPR_WORKSPACE` becomes a dev knob for pointing at a workspace without the picker.

## D25 — Schema object identity is derived, not random (2026-09-08)

**By**: Claude (Phase 3 stage 2).
**Decision**: `SchemaObjectId` for a catalog object is UUIDv5 over the owning connection's id as namespace and `(kind discriminant, native_id)` as name, via `SchemaObjectId::derived`.
**Why**: a cache that cannot be diffed is a cache that must be thrown away on every refresh; kind is in the key because a packed column id can numerically equal a relation OID after OID wraparound.
**Consequences**: renumbering `SchemaObjectKind::discriminant` orphans every cache file in the wild; drivers with no stable native id hash their qualified name into the same field and get rename-as-delete-plus-insert.

## D26 — Incremental refresh diffs an `(oid, xmin)` sweep (2026-09-08)

**By**: Claude (Phase 3 stage 2).
**Decision**: The driver's fingerprint sweep is one query; `SchemaService::refresh_incremental` diffs it against the fingerprints stored with the cached snapshot and re-introspects only the affected schemas. Full refresh is the fallback in four cases: no cached fingerprints, no driver support, an object the cache has never seen, and more than 40% of objects touched.
**Why**: PostgreSQL has no change feed, event triggers would write into the user's database, and a frozen `xmin` produces a false positive (a harmless re-introspect) rather than a missed change.
**Consequences**: re-introspection is per schema, not per object, because catalog queries are shaped by schema and name while the sweep returns only OIDs. A dropped fingerprint carries only `(Table, oid)` — a `pg_class` sweep cannot say whether the relation was a table or a view — so removing it must delete both the `Table`-derived and the `View`-derived id for that oid; whichever one is actually cached is the one that goes.

## D27 — Catalog cache format is bincode behind a versioned header (2026-09-08)

**Superseded by**: D28

**By**: Claude (Phase 3 stage 2), implementing spec decision 4.
**Decision**: `.tcat` files are a fixed header (magic `TCAT`, `u16` format version, `u16` flags, `u64` content hash) followed by `bincode` of the private `CatalogSnapshot` mirror (bincode cannot decode `SchemaSnapshot`'s internally-tagged enum directly — see Consequences). `bincode` 2.x is adopted as a dependency under the D18 rule (small, pure-Rust, already-serde-shaped). Any file whose magic, version or hash does not match is discarded and re-introspected.
**Why**: the catalog is derived data, so the cheapest safe failure mode is to throw it away; that makes format evolution a version bump rather than a migration. `bincode` needs no schema and reuses the serde derives the domain already has. Resolves OD#1 in 07-storage, which had weighed `rkyv` and an SQLite table — `rkyv`'s zero-copy win is real but unmeasured, and it buys a `SAFETY` burden before any number justifies it.
**Consequences**: a second serialization format in the tree (TOML for manifests, JSON for storage, bincode for caches). `CATALOG_FORMAT_VERSION` must be bumped on any layout change, and the load probe in the spec's §8 is the evidence that would justify revisiting the choice. `SchemaObject`'s `#[serde(tag = "kind", ...)]` JSON shape cannot round-trip through bincode's serde bridge (internally-tagged enums need `deserialize_any`, which bincode's non-self-describing `Deserializer` does not implement); `tempr_workspace::catalog` carries a private, externally-tagged mirror (`CatalogObject`/`CatalogSnapshot`) as the bincode wire shape instead, so `tempr_domain` and its JSON format are untouched. Separately, `cargo deny check` flags bincode itself as unmaintained (RUSTSEC-2025-0141: the maintainers stopped development after a harassment incident, not a code defect); `deny.toml` ignores it under this decision's own terms, to be revisited at the same §8 load probe.

---

## D28 — Catalog cache body codec switched to postcard (2026-09-09)

**Supersedes**: D27's format choice.

**By**: Claude (Phase 3 stage 2, dependency follow-up), on the user's call.
**Decision**: The `.tcat` body codec changes from `bincode` to `postcard` (`postcard::to_allocvec` / `postcard::from_bytes`, `default-features = false, features = ["use-std"]` to keep the embedded/`no_std` feature surface — and its `heapless`/`atomic-polyfill` dependency chain — out of the build). `CATALOG_FORMAT_VERSION` bumps from 1 to 2 so any `.tcat` written by the previous code is discarded and re-introspected rather than misread. `deny.toml`'s RUSTSEC-2025-0141 ignore (and its comment) is removed outright.
**Why**: `postcard` is actively maintained where `bincode` is not, is serde-native with a documented wire format, and the switch costs nothing beyond the version bump — the cache is derived data that already discards on any format mismatch, so there is no migration to write. The real cost D27 identified — the private, externally-tagged `CatalogObject`/`CatalogSnapshot` mirror, needed because `SchemaObject`'s internally-tagged JSON shape can't round-trip through a non-self-describing `Deserializer`'s `deserialize_any` requirement — is unchanged: postcard has the identical limitation, so the mirror types stay exactly as D27 built them.
**Consequences**: everything else about D27's design is untouched — the 16-byte header layout (magic, version, flags, FNV-1a content hash), the discard-on-mismatch contract (`Ok(None)`, never `Err`), and `snapshot_content_hash`'s scope (`objects`/`keywords`/`fingerprints`, never the bookkeeping fields) all carry forward as-is. `postcard`'s default features (`heapless-cas`) must stay disabled workspace-wide — enabling them would pull back in an unmaintained transitive dependency (`atomic-polyfill`, RUSTSEC-2023-0089) through `heapless`, defeating the point of this change. Resolves OD#1 in 07-storage.md, updated to point at this entry alongside D27.

## D29 — Nested scroll containers scroll their own axis only (2026-09-11)

**By**: Claude (branch `fix/todo-scroll-direction`), fixing the user-reported wheel bug.
**Decision**: Any element that scrolls in one axis and contains or sits inside another scrollable sets gpui's `restrict_scroll_to_axis` (11-gpui.md hard rule 6). `ResultGrid` is the reference: the `overflow_x_scroll` column container sets it through the builder; the `uniform_list` rows set it through `interactivity().base_style`, because `UniformList` does not implement `StatefulInteractiveElement`, where the builder lives.
**Why**: gpui's `Interactivity::paint_scroll_listener` maps a wheel delta onto the *other* axis whenever an element scrolls in one axis alone and the flag is unset. A horizontal-only wrapper therefore consumes every vertical wheel tick as horizontal scroll, and a vertical-only list consumes shift-wheel as vertical scroll — the grid slid sideways on every wheel tick and shift changed nothing. Zed's own `data_table` example opts into the same flag for the same reason. Restructuring the grid so one element scrolls both axes was rejected: the header must stay in the horizontal container while the rows virtualize vertically, and `restrict_scroll_to_axis` is the upstream-sanctioned opt-out.
**Consequences**: every future scrollable that nests (sidebar trees inside panels, editor inside a split, the palette list) must carry the flag or it will hijack the outer container's wheel; reviewers check for it. A one-axis element that stands alone may keep gpui's default, which is a convenience (a horizontal wheel scrolls a vertical-only list). The grid's column area is also `min_w_full` so the rows' hitbox spans the viewport and the wheel works beside a narrow result set. Regression coverage waits on the gpui-test adoption item in TODO.

## D30 — Catalog records the connected database; the stand-in connection id is derived (2026-10-23)

**By**: Claude (Phase 3 exit sweep, branch `chore/ph3-exit-sweep`), closing two exit criteria.
**Decision**: Two linked changes. (1) `snapshot_schema` records the database the connection is open on (`pg_database` oid + `datname` where `datname = current_database()`) as `SchemaSnapshotEntry::Database` / `SchemaObject::Database`; `SchemaObjectKind::Database` is **appended** (discriminant `5`) and `CATALOG_FORMAT_VERSION` bumps to 3. The in-memory `CatalogCache` deliberately gives a database no arena slot — SQL text cannot resolve one — and a schema-scoped incremental splice keeps exactly one copy because a database belongs to no schema. (2) The `DATABASE_URL` stand-in derives its `ConnectionId` with UUIDv5 over `CONNECTION_NAMESPACE` and the key `postgres://{username}@{host}:{port}/{database}` (password excluded), so the same URL maps to the same `.tcat` cache file across launches.
**Why**: Exit criterion 1 names *databases* among the metadata the cache loads, and criterion 8 requires all intelligence to work offline after the initial load. Without (1) the snapshot could not name the catalog it describes. Without (2) every launch minted a random `ConnectionId`, so a restart while the server was unreachable looked for a `.tcat` under an id no previous session had written — the cold-offline path was structurally impossible. Deriving the id, rather than persisting it beside the stand-in, needs no new file and keeps the cache key stable for the only connection source that exists before the workspace connection picker lands. The password is excluded from the key so rotating a secret does not orphan the cache.
**Consequences**: persisted workspace connections keep their stored random id (`ConnectionId::new()`); only the env stand-in derives. Appending `Database` keeps every existing identity derivation and on-disk discriminant stable, but the version bump deliberately discards pre-Database caches (they are derived data, re-introspected on the next connect). `IntelligenceService` also installs the cached catalog on `ConnectionStateChanged::{Failed, Disconnected}` — with no live connection, the cache is all intelligence needs. Sibling databases remain out of scope: a cluster-wide read or one connection per database is parked in docs/TODO.md. See docs/12-sql-intelligence.md, docs/07-storage.md, docs/03-domain-model.md.

---

## D31 — Plugin API versioned from its first release (2026-11-18)

**By**: User directive with an open option set ("start versioning now, or wait till we have a stable working version"); "start now" chosen.
**Decision**: The plugin API carries an explicit API version from the Phase 4 `tempr_plugin` crate's first release, and it stays at `0.x` — no `1.0` until the user explicitly says the API is ready. Stability is **not** an automatic Phase 4 exit consequence and is **not** inferred from the demo plugin shipping; passing every Phase 4 criterion still leaves the API at `0.x`. `0.x` means the surface may change without a compatibility guarantee. When the user does declare it ready, that version is `1.0`; from then on the API is backward-compatible within a major version — additive change only, removals or signature changes require a major bump. v1 remains static plugins (compiled-in Rust crates); no registry and no dynamic loading (ADR-0002, ADR-0008).
**Why**: Versioning costs one constant and one documented policy, and it is cheapest before the first consumer exists — introducing it after an out-of-tree plugin is written means the first number is assigned retroactively to an API nobody can check. The exit gate is deliberately *not* automatic: a Phase 4 checklist is a proxy for readiness, not a judgement of it, and the user owns the stability claim for a public contract. Gating on an explicit sign-off also keeps `0.x` breaks free — during Phase 4 the API should be expected to move as real consumers (the demo plugin, the migrated core features) push back on it.
**Consequences**: `PluginManifest` gains nothing for API versioning — the host declares the API version, the plugin's own `version` stays a plugin version; a plugin compiled against a different major than the host's `PLUGIN_API_VERSION` is rejected at activation with a typed `PluginError` (matters only once dynamic loading exists). The policy is recorded in docs/08-plugin-api.md, and the stable surface is what `tempr_plugin` re-exports — nothing in `tempr_services`/`tempr_ui` is public API. Phase 4's exit criterion is therefore *versioned and documented*, not *stable*; the `1.0` declaration is a separate user call tracked in docs/TODO.md. Breaking `0.x` changes are expected and need no deprecation path. Plugin distribution (PRODUCT open decision #6) stays open for post-v1; it does not block the static demo plugin.
**Supersedes**: none (revised in place before merge — the `1.0` trigger was the demo plugin; the user set it to explicit sign-off).

---
## D32 — Windows bundle is an MSI installer (2026-11-18)

**By**: User.
**Decision**: The Windows release artifact is an MSI installer. No bare `.exe` bundle is produced.
**Why**: PRODUCT.md §5 already named MSI while docs/16-roadmap.md said `.exe`; the user settled it on MSI. MSI gives a standard install/uninstall path, per-machine or per-user registration, and shortcut/association metadata without a bespoke installer.
**Consequences**: The packaging stage needs an MSI toolchain (`cargo-wix` or WiX Toolset directly) as a build dependency, and bundle metadata (product name, manufacturer, icon, upgrade code) — which depends on PRODUCT open decision #1 (name/branding). docs/16-roadmap.md's Phase 4 exit criterion is corrected to `.msi`.
**Supersedes**: none.

## D33 — Plugins are static crates depending on `tempr_plugin` only (2026-11-19)

**By**: Claude (Phase 4 stage 1), implementing spec decision 2.
**Decision**: A plugin is a Rust crate linked into the binary. Its only internal dependency is `tempr_plugin`; `tempr_plugin` re-exports `tempr_db`'s driver trait, the domain ids and `Value`, and the GPUI types an extension point needs (`AnyElement`, `SharedString`, `Window`, `App`, `FocusHandle`). `tempr_db_postgres` and `plugins/export-csv` are the reference implementations, and registration is one `Vec<Box<dyn Plugin>>` in `crates/tempr/src/plugins.rs`.
**Why**: ADR-0002 and ADR-0008 say Rust-only, plugin-extensible. If a plugin could name `tempr_ui` or `tempr_services`, the "public API" would be whatever happens to be `pub` in those crates, and every internal refactor would be a breaking plugin change. A single re-export surface makes the contract enforceable (remove a re-export and the plugin stops compiling) and makes an out-of-tree plugin a copy of `plugins/export-csv` with a different manifest.
**Consequences**: `tempr_plugin` must re-export any GPUI type a new extension point exposes, even though it never uses it itself — that is deliberate, and the crate's `pub use` block is the API. It also means `tempr_plugin` depends on `tempr_db`, so the driver trait is part of the plugin surface; moving it later is a major API change. Third-party plugin distribution remains post-v1 (D31).

---

## D34 — Completion types split between domain and intelligence (2026-11-19)

**By**: Claude (Phase 4 stage 1), refining spec decision 3 ("completion types move to `tempr_domain`").
**Decision**: `CompletionItem`, `CompletionKind` and the plugin-facing `PluginCompletionRequest` live in `tempr_domain::completion`. `CompletionRequest` — the engine's own request — stays in `tempr_intel`, because it holds `&mut Buffer`. A plugin never sees `CompletionRequest`; the host builds a `PluginCompletionRequest` from the buffer text, cursor offset and prefix.
**Why**: the spec's intent was that `tempr_intel` and `tempr_plugin` can share the result types without a cycle. Moving the request too would have forced `tempr_domain` (or `tempr_plugin`) to depend on `tempr_editor` for `Buffer`, creating exactly the cycle the move was meant to avoid: `editor → domain` is the only legal direction. Splitting also keeps the public contract text-based on purpose — exposing `Buffer` or `Analysis` would freeze internal representations into the plugin API.
**Consequences**: two request types with similar names; docs and code must say which is which. `PluginCompletionRequest` (text, offset, prefix, explicit, connection) is the stable one. `tempr_plugin` depends on `tempr_domain` for the items and on `tempr_db`/`tempr_events`, not on `tempr_intel`.

---

## D35 — One payload action and a host-built context for plugin commands (2026-11-19)

**By**: Claude (Phase 4 stage 1), implementing spec decision 5.
**Decision**: Every plugin command travels through a single GPUI action, `PluginCommand { id }`, declared `#[action(namespace = plugin, no_json)]`. `PluginCommandSpec` carries id, title, category, default keystrokes and a dispatch closure `Fn(&mut Window, &mut App, &CommandContext) -> CommandOutcome`. The host builds `CommandContext { last_run, workspace_root }` and shows the returned `CommandOutcome` in the status bar. Plugins get no service handle.
**Why**: GPUI dispatches by action *type*, and the host cannot name a type a plugin defines at runtime — so one action with a payload is the only shape that serves both the keymap and the palette without per-plugin `actions!` registration. `no_json` keeps `serde`/`schemars` out of the plugin surface: Tempr installs every binding in code and never reads a JSON keymap. A host-built context preserves "no business logic in the UI" (D6) and "plugins never resolve a service": the window decides what a command may see, and read-only data cannot become a write path by accident.
**Consequences**: a plugin cannot hold long-lived state in a command — state belongs in a `Panel` or the plugin struct, and the command closure captures the `Arc` it needs. `CommandContext` is a narrow, versioned struct; adding a field is a `0.x` change (D31). The action cannot be serialized, which is fine because nothing outside the binary constructs it.

---

## D36 — Panels are a trait, not a closure (2026-11-19)

**By**: Claude (Phase 4 stage 1), implementing spec decision 6.
**Decision**: `Panel` is a trait with `panel_id`, `title`, `render(&mut self, &mut Window, &mut App) -> AnyElement` and an optional `focus_handle`. `PluginService` stores `Arc<dyn Panel>`; the dock that renders them lands in stage 3.
**Why**: a panel owns state across frames and needs `&mut Window, &mut App` each time it renders — a `Fn() -> AnyElement` closure cannot own mutable state without interior mutability, and a plugin cannot create a GPUI entity during `activate` because no window exists yet. A trait keeps construction in the plugin and rendering in the host, which is the only split that works with GPUI's entity model.
**Consequences**: panels are host-rendered containers around plugin content; the plugin's `render` must not assume it owns the window or the focus. Panel ids are namespaced like command ids and validated the same way. Stage 3 adds the dock and may add a `Panel::on_activate` hook, which is additive.

---

## D37 — Result renderers return `AnyElement`, fixed at grid construction (2026-11-19)

**By**: Claude (Phase 4 stage 1), implementing spec decision 7 with two refinements.
**Decision**: `ResultRenderer::can_render(&ColumnSpec)` and `render_cell(&Value, &ColumnSpec) -> AnyElement`. `ResultGrid::with_renderers(...)` fixes the chain when the grid is built; per result set the grid resolves the first renderer that claims each column and caches the index. `Value::Null` never reaches a renderer — the built-in formatter handles it. Unclaimed columns also use the built-in formatter, which is not itself a `ResultRenderer`.
**Why**: GPUI's `Element` has associated types and is not object-safe, so `AnyElement` is the only erased form. Fixing the chain at construction matches how the window is built and avoids a lock or a clone on the render path. Keeping NULL and the default text path in the grid means a renderer never has to be defensive, and a zero-plugin build pays no vtable for the common case.
**Consequences**: a plugin cannot swap renderers for an existing grid — a chain is per grid, chosen at construction. `can_render` sees the whole `ColumnSpec`, so type-, name- and driver-type-based claims all work. The planned built-in JSON/bytea/array renderers are not shipped as core renderers; they can become plugins once each has a consumer.

---

## D38 — Activation is ordered, atomic and panic-isolated (2026-11-19)

**By**: Claude (Phase 4 stage 1).
**Decision**: `PluginService::activate_all` orders plugins by manifest `requires` (stable for ties), activates each inside `catch_unwind`, and installs its registrations only after `activate` returns `Ok`. A failed plugin is recorded in `ActivationReport` and skipped; the rest still activate. Cross-plugin duplicate engine/command/panel ids reject the second plugin atomically. Services are connected to the registries after activation (`set_completion_providers`, `driver(...)`, `command_specs()`), never through constructor dependencies.
**Why**: a plugin is third-party code sharing the process; one bad plugin must not take down the editor or half-install itself. Draining registrations only on success is what makes "a failed plugin leaves no trace" true without a rollback path. Constructor wiring would make `PluginService` and `IntelligenceService` mutually dependent (`intel` would need the providers, `plugin` would need `intel` to register them), so the binary attaches them one-way after activation instead.
**Consequences**: `requires` is a startup-order constraint, not a load-time dependency resolution — a cycle is reported as a failed activation, not a deadlock. Deactivation runs in reverse activation order and removes contributions by `PluginId`. A plugin that panics after activation (during a command or render) is not caught by this boundary; those paths need their own isolation if a real plugin misbehaves.

---

## D39 — Every project command runs under a 4 GB memory cap (2026-11-19)

**By**: User directive, after an overlapping build/test/GUI session exhausted the machine.
**Decision**: All builds, tests, lints and GUI runs go through `scripts/capped.sh`, which executes the command in a `systemd-run --user --scope` with `MemoryMax=4G` and `MemorySwapMax=0`. `.cargo/config.toml` sets `build.jobs = 1`. Both limits are overridable only deliberately (`TEMPR_MEMORY_MAX`, `TEMPR_MEMORY_SWAP_MAX`).
**Why**: GPUI debug links are memory-hungry, and running several cargo invocations plus a GUI at once previously took the machine down. A hard cgroup cap makes the failure local to one command instead of the session, and `jobs = 1` prevents independent rustc processes from stacking.
**Consequences**: a capped build that dies at 4 GB must be narrowed (`-p <crate>`) rather than given more memory; the remedy is scoping, not raising the cap. CI is unaffected (it has its own limits). Contributors who bypass the wrapper lose the protection, so `CLAUDE.md` names the wrapper in every command.

---

## D40 — Layer rules are enforced by a test over `cargo metadata` (2026-11-20)

**By**: Claude, picking the next step the user was offered after a `cargo-modules` survey of the workspace.
**Decision**: `crates/tempr/tests/architecture.rs` reads the workspace graph with the `cargo_metadata` crate (`--no-deps`, dev-dependencies excluded) and checks it against an exact allowlist of internal edges per crate. It also asserts that only the binary depends on `tempr_ui`, that only `tempr_ui` and `tempr_plugin` name `gpui*`, that plugin crates import only `tempr_plugin`, and that every workspace crate is classified. A second test seeds each violation into a synthetic graph so the checker cannot pass while enforcing nothing.
**Why**: D6 (no business logic in UI) and the dependency rule were "enforced by Cargo" only in the sense that a missing `[dependencies]` line fails to compile; adding the line is the violation, and nothing caught it except review. `cargo modules --acyclic` is unusable for this (it reports method-to-own-type cycles) and is per-crate, so it cannot see cross-crate edges. `cargo_metadata` was chosen over `guppy`: it is already the format `cargo metadata` emits, pulls in four small crates (`camino`, `semver`, `cargo-platform`, `cargo_metadata`) and needs no graph queries, only direct edges.
**Consequences**: a legitimate new internal edge now requires editing `ALLOWED` in the same PR, which is the intended review prompt. Only direct dependencies are checked, so a transitive path to GPUI (`tempr_services` → `tempr_plugin` → `gpui`) is allowed by design, as docs/14-project-layout.md already states. The dependency is dev-only and passes `cargo deny check`.

---

## D41 — `HighlightKind` lives in `tempr_domain` (2026-11-30)

**By**: Claude, implementing Phase 4 stage 2 as planned in `docs/superpowers/plans/2026-11-30-ph4-stage2-themes.md` (approved with PR #38).
**Decision**: `HighlightKind`, with `COUNT`, `ALL` and an exhaustive `index()`, is defined in `tempr_domain::highlight`. `tempr_editor` re-exports it (`pub use`), so existing imports keep compiling. `ThemeData` will hold `highlight: [u32; HighlightKind::COUNT]` (the spec's `[[u32; 3]; COUNT]` was a typo for one foreground per kind).
**Why**: the spec puts `ThemeData` in `tempr_plugin::theme` and sizes its highlight table by `HighlightKind::COUNT`, but the kind lived in `tempr_editor`, and the layer test from D40 allows `tempr_plugin` only `tempr_domain`, `tempr_events` and `tempr_db`. Adding the edge would make every plugin crate's API depend on the editor; moving a plain enum down costs nothing. Stage 1 made the same move for `CompletionItem` (D34).
**Consequences**: the compile-time exhaustiveness guard moves from the UI's colour `match` to `HighlightKind::index()`, and a test fails until `COUNT` and `ALL` follow a new variant. `architecture.rs` needs no edit.

---

## D42 — `ThemeService` owns theme resolution and persistence (2026-12-01)

**By**: Claude, implementing stage 2 of Phase 4 (plan approved with PR #38).
**Decision**: `tempr_services::ThemeService::resolve` merges builtin themes (passed in by the binary, because they live in `tempr_ui`), plugin themes and the user's `[theme]` settings into one name-ordered list. A plugin theme may not reuse a builtin name; an unknown theme name or malformed accent falls back to `tempr-dark` and returns one notice for the status bar. `cycle`, `select` and `persist` are the only mutations. `persist` runs the file write on a blocking thread, serialised by a lock that reads the active name inside it, so the file always ends at the latest choice. Views read a `Theme` GPUI global and dispatch `theme::CycleTheme`; they hold no resolution or I/O logic.
**Why**: D6 forbids logic in views and the hard rules forbid blocking the UI thread; parsing hex, merging registries and rewriting a user file are both. The shape mirrors keybindings (D23/D24): load and validate once at startup, never lock the user out of a working UI.
**Consequences**: `tempr_services` cannot see `tempr_ui`, so builtin themes are injected rather than imported. The accent override applies to whichever theme is active, including after cycling. A settings file that does not parse is never overwritten: `persist` reports the error and the choice lasts for the session only.

---

## D43 — `toml_edit` for settings write-back (2026-12-01)

**By**: Claude (new dependency, so a decision entry is required).
**Decision**: `tempr_workspace` depends directly on `toml_edit = "0.22"` and `save_theme_choice` edits `settings.toml` through `toml_edit::DocumentMut`, writing a uniquely named temp file and renaming it over the target.
**Why**: the `toml` crate round-trips through a value tree, which would drop the user's comments and formatting and re-order their `[keybindings]`. `toml_edit` 0.22.27 is already in the lock file as `toml` 0.8's own dependency, so this adds no crate to the build (the lock file gains one dependency edge). The unique temp name avoids the fixed-name race parked in docs/TODO.md for `save_manifest`.
**Consequences**: write-back preserves everything outside `[theme].name`. A `settings.toml` that fails to parse is reported and left untouched. If `toml` is bumped past `toml_edit` 0.22, the two must move together.
