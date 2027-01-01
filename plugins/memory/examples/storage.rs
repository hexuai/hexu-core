//! Run a trusted local deployment in disposable directories.
use hexu_inspector_plugin::{INSPECT, Inspector};
use hexu_memory_api::{
    Access, Action, Entry, Namespace, Scope,
    services::{MEMORY, Write},
};
use hexu_memory_plugin::MemoryPlugin;
use hexu_memory_policy_plugin::Grants;
use hexu_memory_records_plugin::MemoryRecords;
use hexu_plugin_api::{
    host::{Catalog, Context, Exports, Plugin},
    registry::Deployment,
};
use hexu_storage_api::{Partition, RECORDS};
use hexu_storage_sqlite_plugin::SqlitePlugin;
use std::{io, path::Path};

struct Client;
impl Plugin for Client {
    fn id(&self) -> &'static str {
        "example-client"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        Ok(Exports::default())
    }
}

pub fn deployment() -> Deployment {
    serde_json::from_str(include_str!("../../../fixtures/storage.json")).unwrap()
}

pub fn catalog(root: &Path, grants: Grants) -> io::Result<Catalog> {
    let mut catalog = Catalog::default();
    catalog.register(Inspector)?;
    catalog.register(SqlitePlugin(
        [
            ("notes".into(), root.join("notes")),
            ("cache".into(), root.join("cache")),
        ]
        .into(),
    ))?;
    catalog.register(MemoryRecords)?;
    catalog.register(grants)?;
    catalog.register(MemoryPlugin)?;
    catalog.register(Client)?;
    Ok(catalog)
}

pub fn main() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let grants = Grants::default();
    let scope = Scope {
        tenant: "demo".into(),
        namespace: Namespace::Bot("assistant".into()),
    };
    for action in [Action::Read, Action::Remember, Action::Forget] {
        grants.set("assistant", &scope, action, true)?;
    }
    let catalog = catalog(temp.path(), grants.clone())?;
    let mut host = catalog.start(deployment()).unwrap();
    if let Some(mode @ ("--html" | "--json")) = std::env::args().nth(1).as_deref() {
        let _lease = host.acquire("preview", "render").unwrap();
        let snapshot = host.inspect(|id| {
            (id == "assistant").then(|| {
                [Action::Read, Action::Remember, Action::Forget]
                    .into_iter()
                    .filter(|&action| grants.allows(id, &scope, action))
                    .map(|action| format!("memory.{action:?} (bot:assistant)"))
                    .collect()
            })
        });
        let report = host.lookup("operator", INSPECT).unwrap().report(snapshot);
        if mode == "--html" {
            println!("{}", report.html()?);
        } else {
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        return Ok(());
    }
    let entry = Entry {
        key: "key".into(),
        text: "Review deployment".into(),
        source: "user".into(),
    };
    let memory = host.lookup("assistant", MEMORY).unwrap();
    assert_eq!(
        memory.remember("assistant", &scope, entry.clone())?,
        Write::Committed
    );
    let partition = Partition {
        tenant: "demo".into(),
        namespace: "bot:assistant".into(),
    };
    let cache = host.lookup("preview", RECORDS).unwrap();
    assert_eq!(cache.get(&partition, "key")?, None);
    cache.put(&partition, "key", b"preview")?;
    assert!(host.lookup("assistant", RECORDS).is_none());
    assert!(host.lookup("preview", MEMORY).is_none());
    assert!(!host.unload("notes"));
    assert!(!host.unload("documents"));
    assert!(!host.unload("memory"));
    assert!(!host.unload("cache"));
    assert!(host.unload("preview") && host.unload("cache"));
    assert_eq!(
        host.lookup("assistant", MEMORY)
            .unwrap()
            .list("assistant", &scope, 1)?,
        std::slice::from_ref(&entry)
    );
    drop(host);
    let host = catalog.start(deployment()).unwrap();
    assert_eq!(
        host.lookup("preview", RECORDS)
            .unwrap()
            .get(&partition, "key")?
            .unwrap(),
        b"preview"
    );
    let memory = host.lookup("assistant", MEMORY).unwrap();
    assert_eq!(memory.recall("assistant", &scope, "deploy", 1)?, [entry]);
    memory.forget("assistant", &scope, "key")?;
    grants.set("assistant", &scope, Action::Read, false)?;
    assert_eq!(
        memory.list("assistant", &scope, 1).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    drop(host);
    grants.set("assistant", &scope, Action::Read, true)?;
    let host = catalog.start(deployment()).unwrap();
    assert!(
        host.lookup("assistant", MEMORY)
            .unwrap()
            .list("assistant", &scope, 1)?
            .is_empty()
    );
    println!("Verified independent stores, restart, deletion, revocation and unload order.");
    Ok(())
}
