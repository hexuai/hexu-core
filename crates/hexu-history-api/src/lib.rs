//! History is independent of working context, memory and native session resume.
pub use hexu_backend_api::{DaemonEvent, Origin};
use hexu_plugin_api::host::Contract;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io;

/// The trusted adapter binds a stable source store and stream. A stream can
/// be a native session, workspace, device, channel or host-wide event feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stream {
    pub tenant: String,
    pub origin: Origin,
    pub store: String,
    pub stream: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventId {
    pub stream: Stream,
    pub native: String,
    pub revision: String,
}

/// Preserve the native type even when no normalized equivalent exists.
/// Include only data approved for this archive's retention scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    pub id: EventId,
    pub kind: String,
    pub source_type: String,
    pub source_schema: String,
    pub observed_ms: Option<i64>,
    pub sequence: Option<u64>,
    pub metadata: Value,
    pub payload: Value,
    /// Opaque reference to retained original bytes, when available.
    pub original: Option<String>,
    /// Exact provenance for summaries, corrections and cross-source links.
    pub evidence: Vec<EventId>,
}

impl Event {
    /// Bridge the existing authorized event bus, including extension types.
    /// Importers must supply stable stream and revision identities across retries.
    pub fn daemon(
        tenant: String,
        store: String,
        stream: String,
        revision: String,
        event: DaemonEvent<Value>,
    ) -> Self {
        let id = EventId {
            stream: Stream {
                tenant,
                origin: event.key.origin,
                store,
                stream,
            },
            native: event.key.id,
            revision,
        };
        Self {
            id,
            kind: event.kind.clone(),
            source_type: event.kind,
            source_schema: "hexu.daemon.v1".into(),
            observed_ms: Some(event.timestamp),
            sequence: event.sequence,
            metadata: serde_json::json!({"workspaceId":event.workspace_id,"agentId":event.agent_id}),
            payload: event.payload,
            original: None,
            evidence: Vec::new(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Accepted {
    New,
    Duplicate,
}

pub trait Archive: Send + Sync {
    /// Conflicting reuse of the same identity returns AlreadyExists.
    fn append(&self, event: &Event) -> io::Result<Accepted>;
    fn get(&self, id: &EventId) -> io::Result<Option<Event>>;
    /// Iterate a stable export by identity. Not a live subscription cursor.
    fn page(
        &self,
        stream: &Stream,
        after: Option<&EventId>,
        limit: usize,
    ) -> io::Result<Vec<Event>>;
}
pub const HISTORY: Contract<dyn Archive> = Contract::new("history.archive", 1);

/// A read-only source plugin. The host persists the opaque next cursor only
/// after the complete batch is accepted. Resume and execution are separate.
pub trait Source: Send + Sync {
    fn read(&self, stream: &Stream, cursor: Option<&str>, limit: usize) -> io::Result<Batch>;
}
pub struct Batch {
    pub events: Vec<Event>,
    pub next: Option<String>,
    pub gaps: Vec<String>,
}
pub const SOURCE: Contract<dyn Source> = Contract::new("history.source", 1);

/// One approved worker per source binding. Any number can share an archive.
/// Callers persist next only after success. A failed prefix is safe to replay.
pub trait Ingest: Send + Sync {
    fn pull(&self, cursor: Option<&str>, limit: usize) -> io::Result<Receipt>;
}
pub const INGEST: Contract<dyn Ingest> = Contract::new("history.ingest", 1);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Receipt {
    pub inserted: usize,
    pub duplicates: usize,
    pub next: Option<String>,
}
