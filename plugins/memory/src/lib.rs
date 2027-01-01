//! Staged service layer. Hosts inject trusted adapters and authenticated callers.
use hexu_memory_api::{Access, Action, Entry, Scope, SearchIndex, Store};
use std::io;

pub struct Memory<'a> {
    pub access: &'a dyn Access,
    pub store: &'a mut dyn Store,
    pub index: Option<&'a mut dyn SearchIndex>,
}

/// A committed write must not be replayed if a secondary index needs repair.
#[derive(Debug, PartialEq, Eq)]
pub enum Write {
    Committed,
    IndexRepairRequired,
}

impl Memory<'_> {
    fn check(&self, principal: &str, scope: &Scope, action: Action) -> io::Result<()> {
        if principal.trim().is_empty()
            || scope.tenant.trim().is_empty()
            || !self.access.allows(principal, scope, action)
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub fn remember(&mut self, principal: &str, scope: &Scope, entry: Entry) -> io::Result<Write> {
        self.check(principal, scope, Action::Remember)?;
        self.store.remember(scope, entry.clone())?;
        if let Some(index) = &mut self.index
            && index.upsert(scope, &entry).is_err()
        {
            return Ok(Write::IndexRepairRequired);
        }
        Ok(Write::Committed)
    }

    pub fn forget(&mut self, principal: &str, scope: &Scope, key: &str) -> io::Result<Write> {
        self.check(principal, scope, Action::Forget)?;
        self.store.forget(scope, key)?;
        if let Some(index) = &mut self.index
            && index.remove(scope, key).is_err()
        {
            return Ok(Write::IndexRepairRequired);
        }
        Ok(Write::Committed)
    }

    pub fn list(&self, principal: &str, scope: &Scope, limit: usize) -> io::Result<Vec<Entry>> {
        self.check(principal, scope, Action::Read)?;
        self.store.list(scope, limit)
    }

    pub fn recall(
        &self,
        principal: &str,
        scope: &Scope,
        query: &str,
        limit: usize,
    ) -> io::Result<Vec<Entry>> {
        self.check(principal, scope, Action::Read)?;
        let Some(index) = &self.index else {
            return self.store.recall(scope, query, limit);
        };
        let mut out = Vec::new();
        for key in index
            .candidates(scope, query, limit)?
            .into_iter()
            .take(limit)
        {
            if let Some(entry) = self.store.get(scope, &key)? {
                out.push(entry);
            }
        }
        Ok(out)
    }
}
