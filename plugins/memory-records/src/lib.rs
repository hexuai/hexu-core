//! Memory owns its document format and search semantics. The engine stores opaque bytes.
use hexu_memory_api::{Entry, Namespace, Scope, Store, services::STORE};
use hexu_plugin_api::host::{Context, Exports, Plugin};
use hexu_storage_api::{Partition, RECORDS, Records};
use serde::{Deserialize, Serialize};
use std::{
    io,
    sync::{Arc, Mutex},
};

pub struct MemoryRecords;
struct Adapter(Arc<dyn Records>);

impl Plugin for MemoryRecords {
    fn id(&self) -> &'static str {
        "memory-records"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let adapter = Adapter(context.require(RECORDS)?);
        let mut exports = Exports::default();
        exports.provide(STORE, Arc::new(Mutex::new(Box::new(adapter))))?;
        Ok(exports)
    }
}

fn partition(scope: &Scope) -> Partition {
    let namespace = match &scope.namespace {
        Namespace::Global => "global".to_owned(),
        Namespace::Bot(id) => format!("bot:{id}"),
        Namespace::Workspace(id) => format!("workspace:{id}"),
        Namespace::Team(id) => format!("team:{id}"),
    };
    Partition {
        tenant: scope.tenant.clone(),
        namespace,
    }
}

#[derive(Serialize, Deserialize)]
enum Document {
    V1 { text: String, source: String },
}

fn decode(key: String, value: &[u8]) -> io::Result<Entry> {
    let Document::V1 { text, source } = serde_json::from_slice(value)?;
    Ok(Entry { key, text, source })
}

impl Store for Adapter {
    fn remember(&mut self, scope: &Scope, entry: Entry) -> io::Result<()> {
        let doc = Document::V1 {
            text: entry.text,
            source: entry.source,
        };
        self.0
            .put(&partition(scope), &entry.key, &serde_json::to_vec(&doc)?)
    }
    fn forget(&mut self, scope: &Scope, key: &str) -> io::Result<()> {
        self.0.remove(&partition(scope), key)
    }
    fn get(&self, scope: &Scope, key: &str) -> io::Result<Option<Entry>> {
        self.0
            .get(&partition(scope), key)?
            .map(|bytes| decode(key.to_owned(), &bytes))
            .transpose()
    }
    fn list(&self, scope: &Scope, limit: usize) -> io::Result<Vec<Entry>> {
        self.recall(scope, "", limit)
    }
    fn recall(&self, scope: &Scope, query: &str, limit: usize) -> io::Result<Vec<Entry>> {
        let partition = partition(scope);
        let mut after: Option<String> = None;
        let mut result = Vec::new();
        while result.len() < limit {
            let size = if query.is_empty() {
                (limit - result.len()).min(128)
            } else {
                128
            };
            let rows = self.0.scan(&partition, after.as_deref(), size)?;
            if rows.is_empty() {
                break;
            }
            for row in rows {
                if after.as_ref().is_some_and(|previous| previous >= &row.key) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "unordered record page",
                    ));
                }
                after = Some(row.key.clone());
                let entry = decode(row.key, &row.value)?;
                if entry.text.contains(query) {
                    result.push(entry);
                    if result.len() == limit {
                        break;
                    }
                }
            }
        }
        Ok(result)
    }
}
