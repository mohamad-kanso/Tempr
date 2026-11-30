#![deny(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

pub mod command;
pub mod completion;
pub mod connection;
pub mod highlight;
pub mod history;
pub mod ids;
pub mod query;
pub mod schema;
pub mod text;
pub mod workspace;

pub use command::{CommandId, KeybindingOverrides};
pub use completion::{CompletionItem, CompletionKind, PluginCompletionRequest};
pub use connection::{Connection, ConnectionState, DriverKind, SecretRef, TlsMode};
pub use highlight::HighlightKind;
pub use history::HistoryEntry;
pub use ids::{
    ConnectionId, HistoryEntryId, PluginId, QueryId, QueryRunId, SchemaObjectId, SchemaSnapshotId,
    SqlFileId, WorkspaceId,
};
pub use query::{
    Batch, ColumnMeta, ColumnSpec, Query, QueryOutcome, QueryRun, ResultSet, Value, ValueType,
};
pub use schema::{SchemaFingerprintRecord, SchemaObject, SchemaObjectKind, SchemaSnapshot};
pub use text::{FuzzyMatch, fuzzy_match};
pub use workspace::{SqlFile, Workspace, WorkspaceSettings};
