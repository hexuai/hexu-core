use hexu_history_api::*;
use hexu_history_plugin::{HistoryPlugin, IngestPlugin};
use hexu_plugin_api::{
    host::{Catalog, Context, Exports, Plugin},
    registry::Deployment,
};
use hexu_storage_sqlite_plugin::SqlitePlugin;
use serde_json::json;
use std::{io, path::Path, sync::Arc};

struct Fixture;
impl Plugin for Fixture {
    fn id(&self) -> &'static str {
        "fixture"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        if context.instance.provides.contains_key("history.source") {
            exports.provide(SOURCE, Arc::new(Fixture))?
        }
        Ok(exports)
    }
}
fn stream(store: &str) -> Stream {
    Stream {
        tenant: "team".into(),
        origin: Origin {
            backend: "hexu".into(),
            host_id: "home".into(),
        },
        store: store.into(),
        stream: "conversation".into(),
    }
}
fn event(s: Stream) -> Event {
    Event {
        id: EventId {
            stream: s,
            native: "same-id".into(),
            revision: "1".into(),
        },
        kind: "message".into(),
        source_type: "user.text".into(),
        source_schema: "fixture.v1".into(),
        observed_ms: None,
        sequence: Some(3),
        metadata: json!({"unknown":{"tags":[1,"two"]}}),
        payload: json!({"text":"original"}),
        original: Some("blob-ref".into()),
        evidence: vec![],
    }
}
impl Source for Fixture {
    fn read(&self, s: &Stream, cursor: Option<&str>, _: usize) -> io::Result<Batch> {
        let mut first = event(s.clone());
        let mut second = first.clone();
        second.id.native = "z".into();
        second.kind = "vendor.future.unknown".into();
        if cursor == Some("wrong") {
            first.id.stream.store = "other".into()
        }
        if cursor == Some("conflict") {
            second.id.native = first.id.native.clone()
        }
        Ok(Batch {
            events: vec![first, second],
            next: Some("end".into()),
            gaps: if cursor == Some("gap") {
                vec!["missing events".into()]
            } else {
                vec![]
            },
        })
    }
}
fn catalog(path: &Path) -> Catalog {
    let mut catalog = Catalog::default();
    catalog
        .register(SqlitePlugin([("store".into(), path.into())].into()))
        .unwrap();
    catalog
        .register(HistoryPlugin {
            tenant: "team".into(),
        })
        .unwrap();
    catalog.register(Fixture).unwrap();
    catalog
        .register(IngestPlugin(
            [
                ("read1".into(), stream("acp")),
                ("read2".into(), stream("sqlite")),
            ]
            .into(),
        ))
        .unwrap();
    catalog
}
fn profile() -> Deployment {
    serde_json::from_value(json!({"instances":[
        {"id":"store","plugin":"storage-sqlite","provides":{"storage.records":1}},
        {"id":"history","plugin":"history","provides":{"history.archive":1},"needs":{"storage.records":{"version":1}}},
        {"id":"a","plugin":"fixture","provides":{"history.source":1}},
        {"id":"b","plugin":"fixture","provides":{"history.source":1}},
        {"id":"read1","plugin":"history-ingest","provides":{"history.ingest":1},"needs":{"history.source":{"version":1,"provider":"a"},"history.archive":{"version":1}}},
        {"id":"read2","plugin":"history-ingest","provides":{"history.ingest":1},"needs":{"history.source":{"version":1,"provider":"b"},"history.archive":{"version":1}}},
        {"id":"caller1","plugin":"fixture","needs":{"history.ingest":{"version":1,"provider":"read1"},"history.archive":{"version":1}}},
        {"id":"caller2","plugin":"fixture","needs":{"history.ingest":{"version":1,"provider":"read2"}}}
    ]})).unwrap()
}

#[test]
fn retry_partial_batches_and_reject_wrong_sources() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut host = catalog(temp.path()).start(profile()).unwrap();
    let source = host.lookup("caller1", INGEST).unwrap();
    assert_eq!(
        source.pull(Some("wrong"), 2).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    for cursor in ["gap", "end"] {
        assert!(source.pull(Some(cursor), 2).is_err())
    }
    assert!(source.pull(None, 1).is_err());
    assert!(source.pull(None, 1025).is_err());
    assert_eq!(
        source.pull(Some("conflict"), 2).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        source.pull(None, 2)?,
        Receipt {
            inserted: 1,
            duplicates: 1,
            next: Some("end".into())
        }
    );
    assert_eq!(
        host.lookup("caller2", INGEST)
            .unwrap()
            .pull(None, 2)?
            .inserted,
        2
    );
    assert!(!host.unload("a"));
    assert!(!host.unload("history"));
    assert!(host.unload("caller2") && host.unload("read2") && host.unload("b"));
    assert_eq!(
        host.lookup("caller1", INGEST)
            .unwrap()
            .pull(None, 2)?
            .duplicates,
        2
    );
    Ok(())
}

#[test]
fn compaction_keeps_sources_and_unknown_metadata_after_restart() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let catalog = catalog(temp.path());
    let host = catalog.start(profile()).unwrap();
    host.lookup("caller1", INGEST).unwrap().pull(None, 2)?;
    let history = host.lookup("caller1", HISTORY).unwrap();
    let original = event(stream("acp"));
    let mut summary = event(stream("derived"));
    summary.kind = "history.summary".into();
    summary.payload = json!({"text":"shorter view"});
    assert!(history.append(&summary).is_err());
    summary.evidence.push(event(stream("absent")).id);
    assert_eq!(
        history.append(&summary).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    summary.evidence = vec![original.id.clone()];
    assert_eq!(history.append(&summary)?, Accepted::New);
    let mut updated = original.clone();
    updated.id.revision = "2".into();
    updated.payload = json!("corrected");
    history.append(&updated)?;
    drop(host);
    let host = catalog.start(profile()).unwrap();
    let history = host.lookup("caller1", HISTORY).unwrap();
    let saved = history.get(&summary.id)?.unwrap();
    assert_eq!(history.get(&saved.evidence[0])?, Some(original.clone()));
    assert_eq!(history.get(&updated.id)?, Some(updated.clone()));
    let page = history.page(&stream("acp"), Some(&updated.id), 1)?;
    assert_eq!(page[0].kind, "vendor.future.unknown");
    assert!(
        history
            .page(&stream("sqlite"), Some(&updated.id), 1)
            .is_err()
    );
    updated.id.stream.tenant = "different".into();
    assert_eq!(
        history.get(&updated.id).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    Ok(())
}

#[test]
fn live_events_do_not_require_a_session() {
    let event=Event::daemon("team".into(),"runtime".into(),"host".into(),"1".into(),
        serde_json::from_value(json!({"backend":"custom","hostId":"h","id":"42","timestamp":1,"type":"new.event","payload":{"future":5}})).unwrap());
    assert_eq!(event.kind, "new.event");
    assert_eq!(event.payload["future"], 5);
    assert_eq!(event.observed_ms, Some(1));
}
