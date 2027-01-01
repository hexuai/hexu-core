#[path = "../examples/storage.rs"]
mod demo;
use hexu_memory_api::{Action, Entry, Namespace, Scope, services::MEMORY};
use hexu_memory_policy_plugin::Grants;
use hexu_plugin_api::host::{Contract, HostError};
use std::io;

#[test]
fn isolated_stores_survive_restart() -> io::Result<()> {
    demo::main()
}

#[test]
fn failed_start_releases_writers_and_rejects_bad_contracts() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let mut catalog = demo::catalog(root.path(), Grants::default())?;
    assert_eq!(
        catalog.register(Grants::default()).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    let mut bad = demo::deployment();
    bad.instances.last_mut().unwrap().plugin = "unknown".into();
    assert!(matches!(
        catalog.start(bad),
        Err(HostError::Unregistered(_))
    ));
    assert_eq!(root.path().read_dir()?.count(), 0);
    let mut bad = demo::deployment();
    bad.instances
        .iter_mut()
        .find(|i| i.id == "documents")
        .unwrap()
        .needs
        .clear();
    assert!(matches!(catalog.start(bad), Err(HostError::Start(_))));
    let mut bad = demo::deployment();
    bad.instances
        .last_mut()
        .unwrap()
        .provides
        .insert("fake".into(), 1.try_into().unwrap());
    assert!(matches!(catalog.start(bad), Err(HostError::Start(_))));
    let host = catalog.start(demo::deployment()).unwrap();
    assert!(
        host.lookup("assistant", Contract::<u32>::new("memory", 1))
            .is_none()
    );
    assert!(
        host.lookup(
            "assistant",
            Contract::<dyn hexu_memory_api::services::Service>::new("memory", 2)
        )
        .is_none()
    );
    Ok(())
}

#[test]
fn acl_partition_and_recall_across_pages() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let grants = Grants::default();
    let host = demo::catalog(root.path(), grants.clone())?
        .start(demo::deployment())
        .unwrap();
    let memory = host.lookup("assistant", MEMORY).unwrap();
    let scope = Scope {
        tenant: "one".into(),
        namespace: Namespace::Bot("agent".into()),
    };
    let write = |key: String, text: &str| {
        memory.remember(
            "actor",
            &scope,
            Entry {
                key,
                text: text.into(),
                source: "test".into(),
            },
        )
    };
    assert_eq!(
        write("x".into(), "denied").unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    grants.set("actor", &scope, Action::Remember, true)?;
    for n in 0..129 {
        write(format!("{n:03}"), "skip")?;
    }
    write("z".into(), "hit")?;
    for other in [
        Scope {
            tenant: "two".into(),
            ..scope.clone()
        },
        Scope {
            namespace: Namespace::Team("agent".into()),
            ..scope.clone()
        },
        Scope {
            namespace: Namespace::Global,
            ..scope.clone()
        },
    ] {
        grants.set("actor", &other, Action::Read, true)?;
        assert!(memory.list("actor", &other, 10)?.is_empty());
    }
    assert!(memory.list("actor", &scope, 1).is_err());
    grants.set("actor", &scope, Action::Read, true)?;
    assert!(memory.list("other", &scope, 1).is_err());
    assert!(memory.forget("actor", &scope, "z").is_err());
    assert!(memory.list("actor", &scope, 0)?.is_empty());
    assert_eq!(memory.list("actor", &scope, 129)?.len(), 129);
    assert_eq!(memory.recall("actor", &scope, "hit", 1)?[0].key, "z");
    Ok(())
}
