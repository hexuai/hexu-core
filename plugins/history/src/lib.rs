//! Each archive instance is bound to one authorized tenant and private provider.
use hexu_history_api::{
    Accepted, Archive, Event, EventId, HISTORY, INGEST, Ingest, Receipt, SOURCE, Source, Stream,
};
use hexu_plugin_api::host::{Context, Exports, Plugin};
use hexu_storage_api::{Partition, RECORDS, Records};
use std::{collections::BTreeMap, io, sync::Arc};

pub struct HistoryPlugin {
    pub tenant: String,
}
struct History {
    tenant: String,
    db: Arc<dyn Records>,
}

impl Plugin for HistoryPlugin {
    fn id(&self) -> &'static str {
        "history"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(
            HISTORY,
            Arc::new(History {
                tenant: self.tenant.clone(),
                db: context.require(RECORDS)?,
            }),
        )?;
        Ok(exports)
    }
}

fn key(id: &EventId) -> io::Result<String> {
    if id.native.trim().is_empty() || id.revision.trim().is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(serde_json::to_string(&(&id.native, &id.revision))?)
}
impl History {
    fn partition(&self, s: &Stream) -> io::Result<Partition> {
        if self.tenant.trim().is_empty() || s.tenant != self.tenant {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if [&s.origin.backend, &s.origin.host_id, &s.store, &s.stream]
            .iter()
            .any(|v| v.trim().is_empty())
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Partition {
            tenant: s.tenant.clone(),
            namespace: serde_json::to_string(&("history.v1", &s.origin, &s.store, &s.stream))?,
        })
    }
}

fn decode(stream: &Stream, expected: &str, bytes: &[u8]) -> io::Result<Event> {
    let event: Event = serde_json::from_slice(bytes)?;
    if &event.id.stream != stream || key(&event.id)? != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(event)
}

impl Archive for History {
    fn append(&self, event: &Event) -> io::Result<Accepted> {
        let p = self.partition(&event.id.stream)?;
        let k = key(&event.id)?;
        if [&event.kind, &event.source_type, &event.source_schema]
            .iter()
            .any(|x| x.trim().is_empty())
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if event.kind == "history.summary" && event.evidence.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        for source in &event.evidence {
            if self.get(source)?.is_none() {
                return Err(io::ErrorKind::NotFound.into());
            }
        }
        if self.db.insert_once(&p, &k, &serde_json::to_vec(event)?)? {
            return Ok(Accepted::New);
        }
        if self.get(&event.id)?.as_ref() == Some(event) {
            Ok(Accepted::Duplicate)
        } else {
            Err(io::ErrorKind::AlreadyExists.into())
        }
    }

    fn get(&self, id: &EventId) -> io::Result<Option<Event>> {
        let k = key(id)?;
        self.db
            .get(&self.partition(&id.stream)?, &k)?
            .map(|data| decode(&id.stream, &k, &data))
            .transpose()
    }

    fn page(
        &self,
        stream: &Stream,
        after: Option<&EventId>,
        limit: usize,
    ) -> io::Result<Vec<Event>> {
        if after.is_some_and(|id| &id.stream != stream) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let cursor = after.map(key).transpose()?;
        self.db
            .scan(&self.partition(stream)?, cursor.as_deref(), limit)?
            .into_iter()
            .map(|r| decode(stream, &r.key, &r.value))
            .collect()
    }
}

/// Instance to trusted stream binding. A source cannot override its destination.
pub struct IngestPlugin(pub BTreeMap<String, Stream>);
struct Reader {
    source: Arc<dyn Source>,
    history: Arc<dyn Archive>,
    stream: Stream,
}

impl Plugin for IngestPlugin {
    fn id(&self) -> &'static str {
        "history-ingest"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let stream = self
            .0
            .get(&context.instance.id)
            .ok_or(io::ErrorKind::PermissionDenied)?
            .clone();
        let reader = Reader {
            source: context.require(SOURCE)?,
            history: context.require(HISTORY)?,
            stream,
        };
        let mut exports = Exports::default();
        exports.provide(INGEST, Arc::new(reader))?;
        Ok(exports)
    }
}
impl Ingest for Reader {
    fn pull(&self, cursor: Option<&str>, limit: usize) -> io::Result<Receipt> {
        if !(1..=1024).contains(&limit) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let batch = self.source.read(&self.stream, cursor, limit)?;
        if !batch.gaps.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "source reported a gap, reconcile before advancing",
            ));
        }
        if batch.events.len() > limit || batch.next.as_deref().is_some_and(|c| Some(c) == cursor) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if batch.events.iter().any(|e| e.id.stream != self.stream) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut receipt = Receipt {
            next: batch.next,
            ..Default::default()
        };
        for event in batch.events {
            match self.history.append(&event)? {
                Accepted::New => receipt.inserted += 1,
                Accepted::Duplicate => receipt.duplicates += 1,
            }
        }
        Ok(receipt)
    }
}
