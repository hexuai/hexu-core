//! Host-managed exact grants. An empty policy denies all requests.
use hexu_memory_api::{Access, Action, Scope, services::ACCESS};
use hexu_plugin_api::host::{Context, Exports, Plugin};
use std::{
    collections::BTreeSet,
    io,
    sync::{Arc, RwLock},
};

type Grant = (String, Scope, Action);
#[derive(Clone, Default)]
pub struct Grants(Arc<RwLock<BTreeSet<Grant>>>);

impl Grants {
    pub fn set(
        &self,
        principal: &str,
        scope: &Scope,
        action: Action,
        allowed: bool,
    ) -> io::Result<()> {
        let mut grants = self
            .0
            .write()
            .map_err(|_| io::Error::other("policy unavailable"))?;
        let grant = (principal.to_owned(), scope.clone(), action);
        if allowed {
            grants.insert(grant);
        } else {
            grants.remove(&grant);
        }
        Ok(())
    }
}

impl Access for Grants {
    fn allows(&self, principal: &str, scope: &Scope, action: Action) -> bool {
        self.0
            .read()
            .is_ok_and(|grants| grants.contains(&(principal.to_owned(), scope.clone(), action)))
    }
}

impl Plugin for Grants {
    fn id(&self) -> &'static str {
        "memory-policy"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(ACCESS, Arc::new(self.clone()))?;
        Ok(exports)
    }
}
