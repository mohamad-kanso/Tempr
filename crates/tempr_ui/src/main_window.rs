//! Root view of the application window.
//!
//! Layout: SQL `EditorView` (top) · `ResultGrid` (middle) · status bar (bottom) · `Palette` overlay.
//! Holds service handles + render state only (D6). Query execution happens
//! in `QueryService` on the tokio runtime; rows and bus events reach this
//! view through channels drained on the foreground executor.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Subscription, Window,
    actions, div, prelude::*, px, rgb,
};
use tempr_domain::{
    Batch, ColumnSpec, CommandId, Connection, ConnectionId, ConnectionState, QueryOutcome,
    QueryRun, QueryRunId,
};
use tempr_events::{AppEvent, EventBus};
use tempr_plugin::{CommandContext, PluginCommand};
use tempr_services::{
    CommandService, ConnectionService, IntelligenceService, PluginService, QueryService,
    RefreshPath, RowSink, SchemaService, ServiceError, ThemeService,
};

use crate::commands;
use crate::components::{
    DiagnosticsSummary, EditorEvent, EditorView, Palette, PaletteEvent, ResultGrid,
};
use crate::events::{self, UiEvent};
use crate::gpui_compat;
use crate::scroll_bench::ScrollBench;
use crate::theme::{self, Theme};

actions!(
    main_window,
    [
        RunQuery,
        CancelQuery,
        DebugScrollBenchmark,
        TogglePalette,
        Quit
    ]
);

actions!(schema, [Refresh, RefreshIncremental, RefreshAllSchemas]);
actions!(theme, [CycleTheme]);

pub const KEY_CONTEXT: &str = "MainWindow";
/// Binding context for main-window commands: active only while no overlay
/// (anything adding `palette::MODAL_CONTEXT` to its key context) is open.
pub const KEY_CONTEXT_NOT_PALETTE: &str = "MainWindow && !Modal";

/// How many frames the scroll benchmark spreads the row sweep over.
const BENCH_TARGET_FRAMES: usize = 600;

/// Messages from the tokio-side [`RowSink`] to the grid.
enum GridMsg {
    Columns(Vec<ColumnSpec>),
    Batch(Batch),
}

struct ChannelSink(UnboundedSender<GridMsg>);

impl RowSink for ChannelSink {
    fn columns(&self, columns: &[ColumnSpec]) {
        let _ = self.0.unbounded_send(GridMsg::Columns(columns.to_vec()));
    }
    fn batch(&self, batch: Batch) {
        let _ = self.0.unbounded_send(GridMsg::Batch(batch));
    }
}

/// Developer knobs, resolved by the binary (env vars) — the UI crate never
/// reads the environment itself.
#[derive(Debug, Clone, Default)]
pub struct DevOptions {
    /// Statement to run as soon as the connection is up.
    pub startup_sql: Option<String>,
    /// After the first query completes, run the scroll benchmark, log the
    /// report, and quit. Any failure on the way also quits (non-zero log
    /// line), so a headless run never hangs.
    pub bench_scroll_then_exit: bool,
    /// Something the binary wants shown in the status bar at startup (e.g.
    /// "settings.toml ignored: …").
    pub startup_notice: Option<String>,
}

/// Service handles the window needs. Built by the binary before GPUI starts.
pub struct Services {
    pub bus: Arc<EventBus>,
    pub connection: Arc<ConnectionService>,
    pub query: Arc<QueryService>,
    pub command: Arc<CommandService>,
    pub schema: Arc<SchemaService>,
    pub intelligence: Arc<IntelligenceService>,
    pub plugin: Arc<PluginService>,
    pub theme: Arc<ThemeService>,
    /// Directory plugins may write exports to. `None` when no workspace is
    /// configured — a plugin command must report that, not guess a path.
    pub workspace_root: Option<PathBuf>,
}

/// Outcome of the tokio-side query task, as seen by the view.
type QueryTaskOutcome = Result<Result<QueryRunId, ServiceError>, tokio::task::JoinError>;

pub struct MainWindow {
    services: Services,
    /// Connection to use for queries; `None` when no `DATABASE_URL` was given.
    connection: Option<Connection>,
    connection_state: ConnectionState,
    editor: Entity<EditorView>,
    grid: Entity<ResultGrid>,
    palette: Entity<Palette>,
    status: String,
    status_is_error: bool,
    diagnostics: Option<DiagnosticsSummary>,
    /// The run in flight, allocated by the view before the task starts so
    /// `CancelQuery` can target it immediately. Cleared only by the task's
    /// outcome — the single owner of "is a query running".
    current_run: Option<QueryRunId>,
    dev: DevOptions,
    bench: Option<ScrollBench>,
    /// Most recently finished run, handed to plugin commands read-only.
    last_run: Option<Arc<QueryRun>>,
    focus_handle: FocusHandle,
    _editor_subscription: Subscription,
    _palette_subscription: Subscription,
    _bus_subscription: tempr_events::Subscription,
}

impl MainWindow {
    pub fn new(
        services: Services,
        connection: Option<Connection>,
        dev: DevOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| EditorView::new("", services.intelligence.clone(), cx));
        let renderers = services.plugin.result_renderers();
        let grid = cx.new(|_| ResultGrid::with_renderers(renderers));
        let command_service = services.command.clone();
        let palette = cx.new(|cx| Palette::new(command_service, window, cx));

        // The palette restores the previous focus itself before emitting.
        let _palette_subscription =
            cx.subscribe_in(&palette, window, |this, _palette, event, window, cx| {
                if let PaletteEvent::Execute(id) = event
                    && !commands::dispatch(id, &this.services.command, window, cx)
                    && !this.dispatch_plugin(id, window, cx)
                {
                    this.set_status(format!("Command {id} is not available here"), true, cx);
                }
                cx.notify();
            });

        let _editor_subscription = cx.subscribe_in(
            &editor,
            window,
            |this, _editor, event, window, cx| match event {
                EditorEvent::Run(sql) => this.run_sql(sql.clone(), window, cx),
                EditorEvent::Notice(text) => this.set_status(text.clone(), true, cx),
                EditorEvent::Changed => {
                    let file = this.editor.read(cx).file_id();
                    this.diagnostics = None;
                    cx.notify();
                    this.services.bus.publish(AppEvent::BufferChanged { file });
                }
            },
        );

        // Bus → UI: drain the bridge channel on the foreground executor.
        let (_bus_subscription, mut rx) = events::bridge(&services.bus);
        cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this
                    .update_in(cx, |this, window, cx| this.on_ui_event(event, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        window.focus(&editor.focus_handle(cx), cx);

        let status = match &connection {
            Some(c) => format!(
                "Connecting to {}@{}:{}/{} …",
                c.username, c.host, c.port, c.database
            ),
            None => {
                "No connection: set DATABASE_URL (postgres://user:pass@host:port/db) and restart."
                    .to_string()
            }
        };

        let startup_notice = dev.startup_notice.clone();
        let mut this = Self {
            services,
            connection,
            connection_state: ConnectionState::Disconnected,
            editor,
            grid,
            palette,
            status,
            status_is_error: false,
            diagnostics: None,
            current_run: None,
            dev,
            bench: None,
            last_run: None,
            focus_handle: cx.focus_handle(),
            _editor_subscription,
            _palette_subscription,
            _bus_subscription,
        };
        this.connect(window, cx);
        if let Some(notice) = startup_notice {
            this.set_status(notice, true, cx);
        }
        this
    }

    fn connection_id(&self) -> Option<ConnectionId> {
        self.connection.as_ref().map(|c| c.id)
    }

    fn set_status(&mut self, text: impl Into<String>, is_error: bool, cx: &mut Context<Self>) {
        self.status = text.into();
        self.status_is_error = is_error;
        cx.notify();
    }

    /// Report a failure. In headless bench mode every failure is terminal:
    /// log it and quit so the run never hangs.
    fn fail(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.dev.bench_scroll_then_exit {
            tracing::error!("{text} — aborting headless run");
            cx.quit();
        }
        self.set_status(text, true, cx);
    }

    // ── connection ───────────────────────────────────────────────────────

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            if self.dev.bench_scroll_then_exit {
                self.fail("No connection configured", cx);
            }
            return;
        };
        let service = self.services.connection.clone();
        let task = gpui_compat::spawn_tokio(cx, async move { service.connect(&connection).await });
        cx.spawn_in(window, async move |this, cx| {
            let outcome = task.await;
            this.update_in(cx, |this, _window, cx| match outcome {
                Ok(Ok(())) => {}
                Ok(Err(e)) => this.fail(format!("Connection failed: {e}"), cx),
                Err(join) => this.fail(format!("Connection task failed: {join}"), cx),
            })
            .ok();
        })
        .detach();
    }

    // ── actions ──────────────────────────────────────────────────────────

    /// Run the statement under the editor's cursor (or its selection); the
    /// editor emits `EditorEvent::Run`, handled above.
    fn run_query_action(&mut self, _: &RunQuery, _: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.run_statement_under_cursor(cx));
    }

    fn cancel_query_action(&mut self, _: &CancelQuery, _: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.current_run else {
            self.set_status("No query running.", false, cx);
            return;
        };
        self.set_status("Cancelling…", false, cx);
        let query_service = self.services.query.clone();
        gpui_compat::spawn_tokio(cx, async move {
            if let Err(e) = query_service.cancel(run).await {
                tracing::warn!(error = %e, "cancel failed");
            }
        })
        .detach();
    }

    fn bench_action(
        &mut self,
        _: &DebugScrollBenchmark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_bench(window, cx);
    }

    fn refresh_schema_action(&mut self, _: &Refresh, _: &mut Window, cx: &mut Context<Self>) {
        self.refresh_schema(false, false, cx);
    }

    fn refresh_incremental_action(
        &mut self,
        _: &RefreshIncremental,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh_schema(false, true, cx);
    }

    fn refresh_all_action(
        &mut self,
        _: &RefreshAllSchemas,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh_schema(true, false, cx);
    }

    /// Switch to the next theme, repaint every window, and remember the
    /// choice. The file write runs on the tokio runtime; a failure to save
    /// leaves the switch in place for this session and says so.
    fn cycle_theme_action(&mut self, _: &CycleTheme, _: &mut Window, cx: &mut Context<Self>) {
        let next = self.services.theme.cycle();
        let name = next.name.to_string();
        cx.set_global(Theme::new(next));
        cx.refresh_windows();
        self.set_status(format!("Theme: {name}"), false, cx);

        let service = self.services.theme.clone();
        let task = gpui_compat::spawn_tokio(cx, async move { service.persist().await });
        cx.spawn(async move |this, cx| {
            let failure = match task.await {
                Ok(Ok(())) => return,
                Ok(Err(e)) => e.to_string(),
                Err(join) => join.to_string(),
            };
            this.update(cx, |this, cx| {
                this.set_status(format!("Theme: {name} (not saved: {failure})"), true, cx);
            })
            .ok();
        })
        .detach();
    }

    fn refresh_schema(&mut self, all: bool, incremental: bool, cx: &mut Context<Self>) {
        let Some(connection) = self.connection_id() else {
            self.set_status("No connection configured (DATABASE_URL).", true, cx);
            return;
        };
        self.set_status(
            if incremental {
                "Checking schema…"
            } else {
                "Refreshing schema…"
            },
            false,
            cx,
        );
        let schema = self.services.schema.clone();
        let task = gpui_compat::spawn_tokio(cx, async move {
            if incremental {
                schema
                    .refresh_incremental(connection)
                    .await
                    .map(|(snapshot, path)| (snapshot, Some(path)))
            } else if all {
                schema
                    .refresh_all_schemas(connection)
                    .await
                    .map(|snapshot| (snapshot, None))
            } else {
                schema
                    .refresh(connection)
                    .await
                    .map(|snapshot| (snapshot, None))
            }
        });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            this.update(cx, |this, cx| match outcome {
                Ok(Ok((snapshot, path))) => {
                    let text = match path {
                        Some(RefreshPath::Unchanged) => "Schema unchanged".to_string(),
                        Some(RefreshPath::Incremental { schemas, touched }) => {
                            format!("Schema refreshed — {touched} changes across {schemas} schemas")
                        }
                        Some(RefreshPath::FullRefresh(_)) | None => {
                            format!("Schema refreshed — {} objects", snapshot.objects.len())
                        }
                    };
                    this.set_status(text, false, cx);
                }
                Ok(Err(e)) => this.set_status(format!("Schema refresh failed: {e}"), true, cx),
                Err(join) => this.set_status(format!("Schema task failed: {join}"), true, cx),
            })
            .ok();
        })
        .detach();
    }

    fn toggle_palette_action(
        &mut self,
        _: &TogglePalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.palette.read(cx).is_open();
        self.palette.update(cx, |p, cx| {
            if open {
                p.close(window, cx)
            } else {
                p.open(window, cx)
            }
        });
    }

    // ── plugin commands ──────────────────────────────────────────────────

    fn plugin_command_action(
        &mut self,
        action: &PluginCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = CommandId::new(action.id.as_ref());
        if !self.dispatch_plugin(&id, window, cx) {
            tracing::warn!(command = %id, "no plugin registered this command");
            self.set_status(format!("Unknown plugin command {id}"), true, cx);
        }
        cx.notify();
    }

    /// Run a plugin command, if one owns `id`.
    ///
    /// The host builds the [`CommandContext`]: a plugin reads the last run and
    /// the workspace directory because the window hands them over, never
    /// because it could reach a service. The returned outcome is what the
    /// status bar shows, so a plugin never touches UI state either.
    fn dispatch_plugin(
        &mut self,
        id: &CommandId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(spec) = self.services.plugin.command(id) else {
            return false;
        };
        let context = CommandContext {
            last_run: self.last_run.clone(),
            workspace_root: self.services.workspace_root.clone(),
        };
        let outcome = (spec.dispatch)(window, cx, &context);
        self.set_status(outcome.message().to_string(), outcome.is_failure(), cx);
        self.services.command.record_executed(id.clone());
        true
    }

    // ── query lifecycle ──────────────────────────────────────────────────

    fn run_sql(&mut self, sql: String, window: &mut Window, cx: &mut Context<Self>) {
        let sql = sql.trim().to_string();
        if sql.is_empty() {
            return;
        }
        let Some(connection_id) = self.connection_id() else {
            self.fail("No connection configured (DATABASE_URL).", cx);
            return;
        };
        if self.connection_state != ConnectionState::Connected {
            self.fail(
                format!(
                    "Not connected ({:?}); cannot run query.",
                    self.connection_state
                ),
                cx,
            );
            return;
        }
        if self.current_run.is_some() {
            self.set_status("A query is already running.", true, cx);
            return;
        }

        let run_id = QueryRunId::new();
        self.current_run = Some(run_id);
        self.grid.update(cx, |grid, cx| {
            grid.reset();
            cx.notify();
        });
        self.set_status("Running…", false, cx);

        let (tx, mut rx) = unbounded::<GridMsg>();
        let sink: Arc<dyn RowSink> = Arc::new(ChannelSink(tx));
        let query_service = self.services.query.clone();

        // 1. DB work on tokio. The sink (and its sender) is dropped when the
        //    service finishes, which closes the channel and ends the loop below.
        let task = gpui_compat::spawn_tokio(cx, async move {
            query_service
                .execute_streaming_with_id(run_id, &sql, connection_id, sink)
                .await
        });

        // 2. Rows → grid on the foreground executor, one notify per batch.
        let grid = self.grid.clone();
        cx.spawn(async move |_this, cx| {
            while let Some(msg) = rx.next().await {
                grid.update(cx, |grid, cx| {
                    match msg {
                        GridMsg::Columns(columns) => grid.set_columns(columns),
                        GridMsg::Batch(batch) => grid.append(batch),
                    }
                    cx.notify();
                });
            }
        })
        .detach();

        // 3. Final outcome → status; runs after (2) has drained (FIFO on the
        //    main thread), so row counts are final.
        cx.spawn_in(window, async move |this, cx| {
            let outcome = task.await;
            this.update_in(cx, |this, window, cx| {
                this.on_query_outcome(run_id, outcome, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn on_query_outcome(
        &mut self,
        run_id: QueryRunId,
        outcome: QueryTaskOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current_run == Some(run_id) {
            self.current_run = None;
        }
        match outcome {
            Ok(Ok(run)) => {
                let rows = self.grid.read(cx).row_count();
                let cols = self.grid.read(cx).column_count();
                if cols == 0 {
                    self.grid.update(cx, |g, cx| {
                        g.set_message("Statement executed; no rows returned.");
                        cx.notify();
                    });
                }
                let completed = self.services.query.completed_run(run);
                let cancelled = completed
                    .as_ref()
                    .is_some_and(|r| r.outcome == QueryOutcome::Cancelled);
                if let Some(completed) = completed {
                    // Plugin commands read this through `CommandContext`; the
                    // handle is replaced per finished run, never mutated.
                    self.last_run = Some(Arc::new(completed));
                }
                if cancelled {
                    self.set_status(
                        format!("Cancelled — {rows} {} (partial)", row_word(rows)),
                        false,
                        cx,
                    );
                } else {
                    self.set_status(format!("Done — {rows} {}", row_word(rows)), false, cx);
                }
                if self.dev.bench_scroll_then_exit {
                    self.start_bench(window, cx);
                }
            }
            Ok(Err(e)) => {
                self.grid.update(cx, |g, cx| {
                    g.set_message(format!("Query failed: {e}"));
                    cx.notify();
                });
                self.fail(format!("Query failed: {e}"), cx);
            }
            Err(join) => self.fail(format!("Query task failed: {join}"), cx),
        }
    }

    fn on_ui_event(&mut self, event: UiEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            UiEvent::ConnectionStateChanged { id, state } if Some(id) == self.connection_id() => {
                self.connection_state = state;
                let text = match state {
                    ConnectionState::Connecting => "Connecting…".to_string(),
                    ConnectionState::Connected => match &self.connection {
                        Some(c) => format!(
                            "Connected to {}@{}:{}/{}",
                            c.username, c.host, c.port, c.database
                        ),
                        None => "Connected".to_string(),
                    },
                    ConnectionState::Reconnecting => "Reconnecting…".to_string(),
                    ConnectionState::Failed => "Connection failed".to_string(),
                    ConnectionState::Disconnected => "Disconnected".to_string(),
                };
                if state == ConnectionState::Failed {
                    self.fail(text, cx);
                } else {
                    self.set_status(text, false, cx);
                }
                if state == ConnectionState::Connected
                    && let Some(sql) = self.dev.startup_sql.take()
                {
                    self.editor
                        .update(cx, |editor, cx| editor.set_text(&sql, cx));
                    self.run_sql(sql, window, cx);
                }
            }
            UiEvent::RowsReceived { run, .. } if self.current_run == Some(run) => {
                let rows = self.grid.read(cx).row_count();
                self.set_status(format!("Running… {rows} {}", row_word(rows)), false, cx);
            }
            UiEvent::DiagnosticsReady { file } if file == self.editor.read(cx).file_id() => {
                let current = self
                    .editor
                    .update(cx, |editor, cx| editor.on_diagnostics(cx));
                if current {
                    self.diagnostics = Some(self.editor.read(cx).diagnostics_summary());
                    cx.notify();
                }
            }
            UiEvent::SchemaRefreshed { connection } if Some(connection) == self.connection_id() => {
                self.diagnostics = None;
                self.editor
                    .update(cx, |editor, cx| editor.on_schema_refreshed(cx));
            }
            UiEvent::SchemaRefreshFailed {
                connection,
                message,
            } if Some(connection) == self.connection_id() => {
                self.set_status(format!("Schema refresh failed: {message}"), true, cx);
            }
            // QueryStarted/QueryFinished: the outcome task owns final status.
            _ => {}
        }
    }

    // ── scroll benchmark ─────────────────────────────────────────────────

    /// Sweep the grid from top to bottom, one `on_next_frame` per step, and
    /// report frame times. Diagnostic for the 60 fps acceptance criterion.
    fn start_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.grid.read(cx).row_count();
        if rows == 0 {
            self.fail("Scroll benchmark: no rows to scroll.", cx);
            return;
        }
        if self.bench.is_some() {
            return;
        }
        let bench = ScrollBench::new(rows, BENCH_TARGET_FRAMES);
        tracing::info!(rows, step = bench.step(), "scroll bench: starting");
        self.set_status(
            format!(
                "Scroll benchmark: {rows} rows, {} rows/frame…",
                bench.step()
            ),
            false,
            cx,
        );
        self.bench = Some(bench);
        cx.on_next_frame(window, |this, window, cx| this.bench_tick(window, cx));
    }

    fn bench_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bench) = self.bench.as_mut() else {
            return;
        };
        match bench.tick(Instant::now()) {
            Some(row) => {
                if bench.frames_recorded().is_multiple_of(100) {
                    let rendered = self.grid.read(cx).last_rendered_rows();
                    tracing::info!(
                        row,
                        frames = bench.frames_recorded(),
                        rendered_rows = ?rendered,
                        "scroll bench: progress"
                    );
                }
                self.grid.update(cx, |grid, cx| {
                    grid.scroll_to_row(row);
                    cx.notify();
                });
                cx.on_next_frame(window, |this, window, cx| this.bench_tick(window, cx));
            }
            None => {
                let report = bench.report();
                self.bench = None;
                let summary = report.summary();
                tracing::info!(
                    frames = report.frames,
                    avg_ms = report.avg.as_secs_f64() * 1e3,
                    p95_ms = report.p95.as_secs_f64() * 1e3,
                    max_ms = report.max.as_secs_f64() * 1e3,
                    dropped = report.dropped,
                    "{summary}"
                );
                self.set_status(summary, report.dropped > 0, cx);
                if self.dev.bench_scroll_then_exit {
                    cx.quit();
                }
            }
        }
    }

    fn connection_dot_color(&self, theme: &Theme) -> u32 {
        match self.connection_state {
            ConnectionState::Connected => theme.colors.success,
            ConnectionState::Connecting | ConnectionState::Reconnecting => theme.colors.accent,
            ConnectionState::Failed => theme.colors.error,
            ConnectionState::Disconnected => theme.colors.text_dim,
        }
    }
}

/// "row"/"rows" for a status line count.
fn row_word(rows: usize) -> &'static str {
    if rows == 1 { "row" } else { "rows" }
}

impl Focusable for MainWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme::active(cx);
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::run_query_action))
            .on_action(cx.listener(Self::cancel_query_action))
            .on_action(cx.listener(Self::bench_action))
            .on_action(cx.listener(Self::toggle_palette_action))
            .on_action(cx.listener(Self::refresh_schema_action))
            .on_action(cx.listener(Self::refresh_incremental_action))
            .on_action(cx.listener(Self::refresh_all_action))
            .on_action(cx.listener(Self::cycle_theme_action))
            .on_action(cx.listener(Self::plugin_command_action))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme.colors.surface))
            .text_color(rgb(theme.colors.text))
            .font_family(theme.fonts.ui_family.clone())
            .text_size(px(theme.fonts.ui_size))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .bg(rgb(theme.colors.surface_raised))
                    .border_b_1()
                    .border_color(rgb(theme.colors.border))
                    .child(div().text_color(rgb(theme.colors.accent)).child("SQL"))
                    .child(
                        div()
                            .flex_1()
                            .text_color(rgb(theme.colors.text_dim))
                            .text_size(px(12.))
                            .child("ctrl-enter runs the statement under the cursor · ctrl-shift-enter runs all · ctrl-shift-p commands"),
                    ),
            )
            .child(
                div()
                    .h(px(260.))
                    .border_b_1()
                    .border_color(rgb(theme.colors.border))
                    .child(self.editor.clone()),
            )
            .child(div().flex_1().min_h_0().child(self.grid.clone()))
            .child(self.palette.clone())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(28.))
                    .px_3()
                    .bg(rgb(theme.colors.surface_raised))
                    .border_t_1()
                    .border_color(rgb(theme.colors.border))
                    .text_size(px(12.))
                    .child(
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(self.connection_dot_color(&theme))),
                    )
                    .child(
                        div()
                            .text_color(rgb(if self.status_is_error {
                                theme.colors.error
                            } else {
                                theme.colors.text_dim
                            }))
                            .child(self.status.clone()),
                    )
                    .children(self.diagnostics.map(|summary| {
                        let color = if summary.errors > 0 {
                            theme.colors.error
                        } else if summary.warnings > 0 {
                            theme.colors.warning
                        } else {
                            theme.colors.text_dim
                        };
                        div()
                            .ml_auto()
                            .text_color(rgb(color))
                            .child(format!("Diagnostics: {}", summary.text()))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::row_word;

    #[test]
    fn row_word_is_singular_only_for_one() {
        assert_eq!(row_word(0), "rows");
        assert_eq!(row_word(1), "row");
        assert_eq!(row_word(2), "rows");
    }
}

#[cfg(test)]
mod view_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use std::time::Duration;

    use async_trait::async_trait;
    use chrono::Utc;
    use gpui::{AnyWindowHandle, AppContext as _, Keystroke, TestAppContext};
    use tempr_db::{
        CancelHandle, DatabaseDriver, DriverConnection, DriverError, EngineId, QueryStream,
        QueryStreamImpl, SchemaScope, SchemaSnapshotEntry,
    };
    use tempr_domain::{
        DriverKind, SchemaObject, SchemaObjectId, SchemaSnapshot, SchemaSnapshotId, SecretRef,
        TlsMode, Value, ValueType,
    };
    use tempr_events::EventBus;

    use super::*;

    /// Minimal driver so `MainWindow` can connect and stream without a
    /// database. Deliberately local: production ships no test-support driver.
    struct MockDriver;

    #[async_trait]
    impl DatabaseDriver for MockDriver {
        fn engine(&self) -> EngineId {
            EngineId(DriverKind::Postgres.engine_name().to_string())
        }

        async fn connect(
            &self,
            _connection: &Connection,
        ) -> Result<Box<dyn DriverConnection>, DriverError> {
            Ok(Box::new(MockConnection))
        }
    }

    struct MockConnection;

    #[async_trait]
    impl DriverConnection for MockConnection {
        async fn execute(
            &mut self,
            _sql: &str,
            _params: &[Value],
        ) -> Result<QueryStream, DriverError> {
            let columns = vec![ColumnSpec {
                name: "n".into(),
                ordinal: 0,
                data_type: "int8".into(),
                value_type: ValueType::Int,
                nullable: false,
                table_schema: None,
                table_name: None,
            }];
            let batches = (0..2)
                .map(|b| Batch {
                    rows: (0..2)
                        .map(|r| vec![Value::Int8((b * 2 + r) as i64)])
                        .collect(),
                    batch_index: b,
                })
                .collect();
            Ok(QueryStream::new(
                Box::new(MockStream { columns, batches }),
                2,
            ))
        }

        async fn cancel(&mut self) -> Result<(), DriverError> {
            Ok(())
        }

        fn is_closed(&self) -> bool {
            false
        }

        fn cancel_handle(&self) -> Box<dyn CancelHandle> {
            Box::new(NoopCancel)
        }

        async fn snapshot_schema(
            &mut self,
            _scope: SchemaScope,
        ) -> Result<Vec<SchemaSnapshotEntry>, DriverError> {
            Ok(Vec::new())
        }
    }

    struct NoopCancel;

    #[async_trait]
    impl CancelHandle for NoopCancel {
        async fn cancel(&self) -> Result<(), DriverError> {
            Ok(())
        }
    }

    /// Two batches of two single-int rows.
    struct MockStream {
        columns: Vec<ColumnSpec>,
        batches: std::collections::VecDeque<Batch>,
    }

    #[async_trait]
    impl QueryStreamImpl for MockStream {
        fn columns(&self) -> &[ColumnSpec] {
            &self.columns
        }

        async fn next_batch(&mut self) -> Result<Option<Batch>, DriverError> {
            Ok(self.batches.pop_front())
        }

        fn rows_affected(&self) -> u64 {
            0
        }
    }

    fn mock_connection() -> Connection {
        Connection {
            id: ConnectionId::new(),
            name: "mock".into(),
            driver: DriverKind::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "db".into(),
            username: "u".into(),
            password: "p".into(),
            secret_ref: SecretRef {
                vault_key: "k".into(),
            },
            tls: TlsMode::Disable,
        }
    }

    /// The driver's connect/execute finish on tokio threads, so the test has
    /// to keep draining the foreground queue until the state it waits for
    /// shows up. The bound turns a stuck bridge into a failure, not a hang.
    /// The builtin themes with no settings file: enough for any test that
    /// does not care which theme is active.
    fn test_theme() -> Arc<ThemeService> {
        ThemeService::resolve_defaults(theme::builtin::all(), theme::builtin::DEFAULT_NAME, None)
            .expect("builtin themes")
            .service
    }

    fn settle(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
        for _ in 0..500 {
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("timed out waiting for background work");
    }

    /// `public.users(id)`: enough for the analyzer to reject an unknown
    /// column and emit one error diagnostic.
    fn users_snapshot() -> SchemaSnapshot {
        let table = SchemaObjectId::new();
        SchemaSnapshot {
            id: SchemaSnapshotId::new(),
            connection_id: ConnectionId::new(),
            version: 1,
            fetched_at: Utc::now(),
            objects: vec![
                SchemaObject::Table {
                    id: table,
                    schema: "public".into(),
                    name: "users".into(),
                    estimated_rows: Some(1),
                },
                SchemaObject::Column {
                    id: SchemaObjectId::new(),
                    parent_id: table,
                    name: "id".into(),
                    data_type: "text".into(),
                    nullable: true,
                    ordinal: 0,
                    default: None,
                },
            ],
            keywords: vec!["select".into(), "from".into()],
            fingerprints: Vec::new(),
        }
    }

    fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
    }

    fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keystroke: &str) {
        let keystroke = Keystroke::parse(keystroke).expect("valid keystroke");
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(keystroke, cx);
        })
        .unwrap();
    }

    /// The binding layers meet here: a window command (`RunQuery`) runs on the
    /// focused editor, `ctrl-shift-p` opens the palette, and while the palette
    /// is open its `Modal` context suspends the window-level binding
    /// (`MainWindow && !Modal`) so its keys belong to the overlay.
    #[gpui::test]
    fn the_palette_suspends_window_bindings_and_returns_focus_to_the_editor(
        cx: &mut TestAppContext,
    ) {
        let bus = Arc::new(EventBus::new());
        let connection = ConnectionService::new(bus.clone());
        let query = QueryService::new(bus.clone(), connection.clone());
        let schema = SchemaService::new(bus.clone(), connection.clone());
        let intelligence = IntelligenceService::new(bus.clone(), schema.clone());
        let command = CommandService::new(bus.clone());
        let plugin = PluginService::new(bus.clone(), command.clone());
        cx.update(|cx| commands::install(cx, &command, &[]));
        let services = Services {
            bus,
            connection,
            query,
            command,
            schema,
            intelligence,
            plugin,
            theme: test_theme(),
            workspace_root: None,
        };
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        let editor = cx.read(|cx| root.read(cx).expect("root").editor.clone());
        let editor_focus = cx.read(|cx| editor.read(cx).focus_handle(cx));
        let palette_open = |cx: &mut TestAppContext| {
            cx.read(|cx| root.read(cx).expect("root").palette.read(cx).is_open())
        };

        let notices = Rc::new(RefCell::new(0));
        let sink = notices.clone();
        let _subscription = cx.update(|cx| {
            cx.subscribe(&editor, move |_, event: &EditorEvent, _| {
                if matches!(event, EditorEvent::Notice(_)) {
                    *sink.borrow_mut() += 1;
                }
            })
        });

        draw(cx, window);
        assert_eq!(
            cx.update_window(window, |_, window, cx| window.focused(cx))
                .unwrap(),
            Some(editor_focus.clone()),
            "the editor owns focus when the window opens"
        );

        // Closed: ctrl-enter reaches `RunQuery`; the empty editor answers
        // with a Notice.
        press(cx, window, "ctrl-enter");
        assert_eq!(
            *notices.borrow(),
            1,
            "ctrl-enter must run the window command"
        );

        // Open: the palette takes focus and adds `Modal`.
        press(cx, window, "ctrl-shift-p");
        draw(cx, window);
        assert!(palette_open(cx), "ctrl-shift-p must open the palette");

        // While the palette is modal the same keystroke must not reach the
        // editor. Enter belongs to the palette now, not to the window.
        press(cx, window, "ctrl-enter");
        assert_eq!(
            *notices.borrow(),
            1,
            "the palette's Modal context must suspend window-level bindings"
        );

        // Escape closes it, restores focus and the binding works again.
        press(cx, window, "escape");
        assert!(!palette_open(cx), "escape must close the palette");
        assert_eq!(
            cx.update_window(window, |_, window, cx| window.focused(cx))
                .unwrap(),
            Some(editor_focus),
            "the palette must hand focus back to the editor"
        );
        press(cx, window, "ctrl-enter");
        assert_eq!(
            *notices.borrow(),
            2,
            "closing the palette must re-enable the window binding"
        );
    }

    /// The edit's analysis is debounced, and the test clock never advances
    /// under `TestAppContext`, so the analysis is computed directly here.
    /// `analyze` publishes `DiagnosticsReady` on the bus; only the bridge
    /// task and `on_ui_event` can put it into the status-bar segment.
    #[gpui::test]
    fn diagnostics_ready_from_the_bus_fills_the_status_bar_summary(cx: &mut TestAppContext) {
        let bus = Arc::new(EventBus::new());
        let connection = ConnectionService::new(bus.clone());
        let query = QueryService::new(bus.clone(), connection.clone());
        let schema = SchemaService::new(bus.clone(), connection.clone());
        let intelligence = IntelligenceService::new(bus.clone(), schema.clone());
        intelligence.install_snapshot(&users_snapshot());
        let command = CommandService::new(bus.clone());
        let plugin = PluginService::new(bus.clone(), command.clone());
        cx.update(|cx| commands::install(cx, &command, &[]));
        let services = Services {
            bus,
            connection,
            query,
            command,
            schema,
            intelligence: intelligence.clone(),
            plugin,
            theme: test_theme(),
            workspace_root: None,
        };
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let editor = cx.read(|cx| root.read(cx).expect("root").editor.clone());

        let text = "select zz from users";
        let (file, revision) = cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                editor.set_text(text, cx);
                (editor.file_id(), editor.revision())
            })
        });
        assert_eq!(
            cx.read(|cx| root.read(cx).expect("root").diagnostics),
            None,
            "no summary until the analysis lands"
        );

        intelligence.analyze(file, revision, text);
        cx.run_until_parked();

        assert_eq!(
            cx.read(|cx| root.read(cx).expect("root").diagnostics),
            Some(DiagnosticsSummary {
                errors: 1,
                warnings: 0
            }),
            "the bus event must reach the status-bar summary"
        );
    }

    /// The window binding (`ctrl-enter` → editor `Run` → `run_sql` →
    /// `QueryService` on tokio → channel sink → grid → outcome status) with a
    /// driver that never opens a socket.
    #[gpui::test]
    fn ctrl_enter_streams_the_mock_query_into_the_grid(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_tokio::init(cx);
            cx.background_executor().allow_parking();
        });
        let bus = Arc::new(EventBus::new());
        let connection_service = ConnectionService::new(bus.clone());
        connection_service.register_driver(Arc::new(MockDriver));
        let query = QueryService::new(bus.clone(), connection_service.clone());
        let schema = SchemaService::new(bus.clone(), connection_service.clone());
        let intelligence = IntelligenceService::new(bus.clone(), schema.clone());
        let command = CommandService::new(bus.clone());
        let plugin = PluginService::new(bus.clone(), command.clone());
        cx.update(|cx| commands::install(cx, &command, &[]));
        let services = Services {
            bus,
            connection: connection_service,
            query,
            command,
            schema,
            intelligence,
            plugin,
            theme: test_theme(),
            workspace_root: None,
        };
        let root = cx.add_window(|window, cx| {
            MainWindow::new(
                services,
                Some(mock_connection()),
                DevOptions::default(),
                window,
                cx,
            )
        });
        let window = *root;
        let editor = cx.read(|cx| root.read(cx).expect("root").editor.clone());

        settle(cx, |cx| {
            cx.read(|cx| root.read(cx).expect("root").connection_state)
                == ConnectionState::Connected
        });
        draw(cx, window);

        editor.update(cx, |editor, cx| editor.set_text("select n from t", cx));
        press(cx, window, "ctrl-enter");

        settle(cx, |cx| {
            cx.read(|cx| {
                let root = root.read(cx).expect("root");
                root.grid.read(cx).row_count() == 4 && root.current_run.is_none()
            })
        });

        let (rows, columns, status) = cx.read(|cx| {
            let root = root.read(cx).expect("root");
            (
                root.grid.read(cx).row_count(),
                root.grid.read(cx).column_count(),
                root.status.clone(),
            )
        });
        assert_eq!(rows, 4, "both streamed batches reach the grid");
        assert_eq!(columns, 1, "the column metadata arrives first");
        assert_eq!(status, "Done — 4 rows", "the outcome task owns the status");
    }

    /// A plugin that contributes one command and counts host dispatches.
    struct CounterPlugin {
        manifest: tempr_plugin::PluginManifest,
        hits: Arc<std::sync::atomic::AtomicUsize>,
        keystroke: &'static str,
    }

    impl CounterPlugin {
        fn new(keystroke: &'static str) -> Self {
            Self {
                manifest: tempr_plugin::PluginManifest {
                    id: "dev.tempr.test",
                    name: "Test plugin",
                    version: "0.1.0",
                    api_version: tempr_plugin::PLUGIN_API_VERSION,
                    requires: &[],
                    capabilities: &[tempr_plugin::Capability::CommandContribution],
                },
                hits: Arc::default(),
                keystroke,
            }
        }
    }

    impl tempr_plugin::Plugin for CounterPlugin {
        fn manifest(&self) -> &tempr_plugin::PluginManifest {
            &self.manifest
        }

        fn activate(
            &mut self,
            cx: &mut tempr_plugin::PluginContext<'_>,
        ) -> Result<(), tempr_plugin::PluginError> {
            let hits = self.hits.clone();
            cx.register_command(tempr_plugin::PluginCommandSpec::new(
                CommandId::new("dev.tempr.test::count"),
                "Export last run as CSV",
                "Plugin",
                &[self.keystroke],
                move |_window, _cx, _context| {
                    hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    tempr_plugin::CommandOutcome::done("Exported 2 rows to last-run.csv")
                },
            ))
        }
    }

    /// Services with one activated plugin. Returns the specs so the caller can
    /// install the keybindings, exactly as the binary does.
    fn services_with_plugin(
        plugin: CounterPlugin,
    ) -> (Services, Vec<tempr_plugin::PluginCommandSpec>) {
        let bus = Arc::new(EventBus::new());
        let connection = ConnectionService::new(bus.clone());
        let query = QueryService::new(bus.clone(), connection.clone());
        let schema = SchemaService::new(bus.clone(), connection.clone());
        let intelligence = IntelligenceService::new(bus.clone(), schema.clone());
        let command = CommandService::new(bus.clone());
        let plugin_service = PluginService::new(bus.clone(), command.clone());
        let report = plugin_service.activate_all(vec![Box::new(plugin)]);
        assert!(report.all_activated(), "{:?}", report.failed);
        let specs = plugin_service.command_specs();
        let services = Services {
            bus,
            connection,
            query,
            command,
            schema,
            intelligence,
            plugin: plugin_service,
            theme: test_theme(),
            workspace_root: Some(PathBuf::from("/tmp/tempr-test")),
        };
        (services, specs)
    }

    #[gpui::test]
    fn a_plugin_command_runs_from_its_default_keystroke(cx: &mut TestAppContext) {
        let plugin = CounterPlugin::new("ctrl-alt-y");
        let hits = plugin.hits.clone();
        let (services, specs) = services_with_plugin(plugin);
        cx.update(|cx| commands::install(cx, &services.command, &specs));
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        draw(cx, window);

        press(cx, window, "ctrl-alt-y");
        draw(cx, window);

        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
        let status = cx.read(|cx| root.read(cx).expect("root").status.clone());
        assert!(
            status.contains("Exported 2 rows"),
            "the command's outcome must reach the status bar, got {status:?}"
        );
    }

    #[gpui::test]
    fn ctrl_alt_t_switches_the_theme_and_remembers_the_choice(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = dir.path().join("settings.toml");
        let (mut services, specs) = services_with_plugin(CounterPlugin::new("ctrl-alt-y"));
        services.theme = ThemeService::resolve_defaults(
            theme::builtin::all(),
            theme::builtin::DEFAULT_NAME,
            Some(settings.clone()),
        )
        .expect("builtin themes")
        .service;
        let active = services.theme.active();
        cx.update(|cx| {
            gpui_tokio::init(cx);
            commands::install(cx, &services.command, &specs);
            cx.set_global(Theme::new(active));
        });
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        draw(cx, window);
        let (name, surface) = cx.read(|cx| {
            (
                theme::theme(cx).name.to_string(),
                theme::theme(cx).colors.surface,
            )
        });
        assert_eq!(name, theme::builtin::DARK_NAME);

        press(cx, window, "ctrl-alt-t");
        draw(cx, window);

        let (name, light_surface) = cx.read(|cx| {
            (
                theme::theme(cx).name.to_string(),
                theme::theme(cx).colors.surface,
            )
        });
        assert_eq!(
            name,
            theme::builtin::LIGHT_NAME,
            "the global follows the command"
        );
        assert_ne!(light_surface, surface, "the repaint reads the new surface");
        let status = cx.read(|cx| root.read(cx).expect("root").status.clone());
        assert_eq!(status, "Theme: tempr-light");

        settle(cx, |_| settings.exists());
        let saved = std::fs::read_to_string(&settings).expect("settings written");
        assert!(saved.contains("tempr-light"), "{saved}");

        press(cx, window, "ctrl-alt-t");
        let name = cx.read(|cx| theme::theme(cx).name.to_string());
        assert_eq!(name, theme::builtin::DARK_NAME, "cycling wraps");
    }

    #[gpui::test]
    fn a_failed_save_keeps_the_switch_and_says_so(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = dir.path().join("settings.toml");
        std::fs::write(&settings, "[keybindings\nbroken").expect("write");
        let (mut services, specs) = services_with_plugin(CounterPlugin::new("ctrl-alt-y"));
        services.theme = ThemeService::resolve_defaults(
            theme::builtin::all(),
            theme::builtin::DEFAULT_NAME,
            Some(settings.clone()),
        )
        .expect("builtin themes")
        .service;
        let active = services.theme.active();
        cx.update(|cx| {
            gpui_tokio::init(cx);
            commands::install(cx, &services.command, &specs);
            cx.set_global(Theme::new(active));
        });
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        draw(cx, window);

        press(cx, window, "ctrl-alt-t");

        settle(cx, |cx| {
            cx.read(|cx| root.read(cx).expect("root").status.contains("not saved"))
        });
        let name = cx.read(|cx| theme::theme(cx).name.to_string());
        assert_eq!(name, theme::builtin::LIGHT_NAME, "the switch stands");
        assert_eq!(
            std::fs::read_to_string(&settings).expect("read"),
            "[keybindings\nbroken",
            "a settings file that does not parse is never overwritten"
        );
    }

    #[gpui::test]
    fn a_plugin_command_runs_from_the_palette(cx: &mut TestAppContext) {
        let plugin = CounterPlugin::new("ctrl-alt-y");
        let hits = plugin.hits.clone();
        let (services, specs) = services_with_plugin(plugin);
        cx.update(|cx| commands::install(cx, &services.command, &specs));
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        draw(cx, window);

        press(cx, window, "ctrl-shift-p");
        for ch in "export".chars() {
            press(cx, window, &ch.to_string());
        }
        draw(cx, window);
        press(cx, window, "enter");
        draw(cx, window);

        assert_eq!(
            hits.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "enter on a palette hit must dispatch the plugin command"
        );
    }

    #[gpui::test]
    fn an_unknown_plugin_command_is_a_no_op_with_a_notice(cx: &mut TestAppContext) {
        let plugin = CounterPlugin::new("ctrl-alt-y");
        let hits = plugin.hits.clone();
        let (services, specs) = services_with_plugin(plugin);
        cx.update(|cx| commands::install(cx, &services.command, &specs));
        let root = cx.add_window(|window, cx| {
            MainWindow::new(services, None, DevOptions::default(), window, cx)
        });
        let window = *root;
        draw(cx, window);

        cx.update_window(window, |_, window, cx| {
            window.dispatch_action(Box::new(PluginCommand::new("dev.tempr.absent::run")), cx);
        })
        .unwrap();
        draw(cx, window);

        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);
        let status = cx.read(|cx| root.read(cx).expect("root").status.clone());
        assert!(status.contains("Unknown plugin command"), "got {status:?}");
    }
}
