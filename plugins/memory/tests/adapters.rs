use hexu_memory_api::*;
use hexu_memory_plugin::*;
use std::{collections::BTreeMap, io};

#[derive(Default)]
struct Records(BTreeMap<(Scope, String), Entry>);
impl Store for Records {
    fn remember(&mut self, s: &Scope, e: Entry) -> io::Result<()> {
        self.0.insert((s.clone(), e.key.clone()), e);
        Ok(())
    }
    fn forget(&mut self, s: &Scope, k: &str) -> io::Result<()> {
        self.0.remove(&(s.clone(), k.into()));
        Ok(())
    }
    fn get(&self, s: &Scope, k: &str) -> io::Result<Option<Entry>> {
        Ok(self.0.get(&(s.clone(), k.into())).cloned())
    }
    fn list(&self, s: &Scope, l: usize) -> io::Result<Vec<Entry>> {
        self.recall(s, "", l)
    }
    fn recall(&self, s: &Scope, q: &str, l: usize) -> io::Result<Vec<Entry>> {
        Ok(self
            .0
            .iter()
            .filter(|((scope, _), v)| scope == s && v.text.contains(q))
            .take(l)
            .map(|(_, e)| e.clone())
            .collect())
    }
}
struct Policy;
impl Access for Policy {
    fn allows(&self, p: &str, s: &Scope, _: Action) -> bool {
        p == "bot" && s.tenant == "one" && s.namespace == Namespace::Bot("bot".into())
    }
}
struct StaleIndex;
impl SearchIndex for StaleIndex {
    fn candidates(&self, _: &Scope, _: &str, _: usize) -> io::Result<Vec<String>> {
        Ok(vec!["fact".into()])
    }
    fn upsert(&mut self, _: &Scope, _: &Entry) -> io::Result<()> {
        Ok(())
    }
    fn remove(&mut self, _: &Scope, _: &str) -> io::Result<()> {
        Err(io::Error::other("offline"))
    }
}
#[test]
fn scope_and_deletion_survive_index_changes() {
    let scope = Scope {
        tenant: "one".into(),
        namespace: Namespace::parse("bot:bot").unwrap(),
    };
    let mut store = Records::default();
    let mut index = StaleIndex;
    let mut svc = Memory {
        access: &Policy,
        store: &mut store,
        index: None,
    };
    let entry = Entry {
        key: "fact".into(),
        text: "hello".into(),
        source: "user".into(),
    };
    svc.remember("bot", &scope, entry.clone()).unwrap();
    assert_eq!(svc.recall("bot", &scope, "hello", 1).unwrap(), [entry]);
    assert!(svc.list("other", &scope, 1).is_err());
    assert!(
        svc.list(
            "bot",
            &Scope {
                tenant: "two".into(),
                ..scope.clone()
            },
            1
        )
        .is_err()
    );
    assert!(
        svc.list(
            "bot",
            &Scope {
                namespace: Namespace::Global,
                ..scope.clone()
            },
            1
        )
        .is_err()
    );
    svc.index = Some(&mut index);
    assert_eq!(svc.recall("bot", &scope, "semantic", 1).unwrap().len(), 1);
    assert_eq!(
        svc.forget("bot", &scope, "fact").unwrap(),
        Write::IndexRepairRequired
    );
    assert!(svc.recall("bot", &scope, "semantic", 1).unwrap().is_empty());
}
