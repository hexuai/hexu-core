use super::{Memory, Write};
use hexu_memory_api::{Entry, Scope, services::*};
use hexu_plugin_api::host::{Context, Exports, Plugin};
use std::{io, sync::Arc};

pub struct MemoryPlugin;

struct Mounted {
    policy: Arc<Policy>,
    store: Arc<Storage>,
    index: Option<Arc<Index>>,
}

impl Plugin for MemoryPlugin {
    fn id(&self) -> &'static str {
        "memory"
    }

    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let mounted = Mounted {
            policy: context.require(ACCESS)?,
            store: context.require(STORE)?,
            // A mounted index receives every write. Declare it as required
            // until a coordinated detach or reindex can guarantee consistency.
            index: if context.instance.needs.contains_key("memory.index") {
                Some(context.require(INDEX)?)
            } else {
                None
            },
        };
        let mut exports = Exports::default();
        exports.provide(MEMORY, Arc::new(mounted))?;
        Ok(exports)
    }
}

impl Mounted {
    fn with_memory<T>(&self, f: impl FnOnce(&mut Memory<'_>) -> io::Result<T>) -> io::Result<T> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| io::Error::other("memory store unavailable"))?;
        let mut index = self
            .index
            .as_ref()
            .map(|i| {
                i.lock()
                    .map_err(|_| io::Error::other("memory index unavailable"))
            })
            .transpose()?;
        f(&mut Memory {
            access: self.policy.as_ref(),
            store: store.as_mut(),
            index: index
                .as_mut()
                .map(|i| i.as_mut() as &mut dyn hexu_memory_api::SearchIndex),
        })
    }
}

impl Service for Mounted {
    fn remember(&self, p: &str, s: &Scope, e: Entry) -> io::Result<Write> {
        self.with_memory(|m| m.remember(p, s, e))
    }
    fn forget(&self, p: &str, s: &Scope, k: &str) -> io::Result<Write> {
        self.with_memory(|m| m.forget(p, s, k))
    }
    fn list(&self, p: &str, s: &Scope, l: usize) -> io::Result<Vec<Entry>> {
        self.with_memory(|m| m.list(p, s, l))
    }
    fn recall(&self, p: &str, s: &Scope, q: &str, l: usize) -> io::Result<Vec<Entry>> {
        self.with_memory(|m| m.recall(p, s, q, l))
    }
}
