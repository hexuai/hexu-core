//! Host-facing memory contracts. Engines are injected by the host.
use std::io;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Namespace {
    Global,
    Workspace(String),
    Team(String),
    Bot(String),
}

impl Namespace {
    pub fn parse(name: &str) -> Option<Self> {
        if name == "global" {
            return Some(Self::Global);
        }
        let (kind, id) = name.split_once(':')?;
        if id.trim().is_empty() || id.chars().any(char::is_control) {
            return None;
        }
        Some(match kind {
            "workspace" => Self::Workspace(id.into()),
            "team" => Self::Team(id.into()),
            "bot" => Self::Bot(id.into()),
            _ => return None,
        })
    }
}

/// The host supplies the tenant. Global means global within this tenant.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Scope {
    pub tenant: String,
    pub namespace: Namespace,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub key: String,
    pub text: String,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Read,
    Remember,
    Forget,
}

pub trait Access {
    fn allows(&self, principal: &str, scope: &Scope, action: Action) -> bool;
}

/// A single configured source of truth per scope. Keys are opaque.
pub trait Store {
    fn remember(&mut self, scope: &Scope, entry: Entry) -> io::Result<()>;
    fn forget(&mut self, scope: &Scope, key: &str) -> io::Result<()>;
    fn get(&self, scope: &Scope, key: &str) -> io::Result<Option<Entry>>;
    fn list(&self, scope: &Scope, limit: usize) -> io::Result<Vec<Entry>>;
    fn recall(&self, scope: &Scope, query: &str, limit: usize) -> io::Result<Vec<Entry>>;
}

/// Optional text, vector or hybrid search engine. Results are candidate keys only.
pub trait SearchIndex {
    fn candidates(&self, scope: &Scope, query: &str, limit: usize) -> io::Result<Vec<String>>;
    fn upsert(&mut self, scope: &Scope, entry: &Entry) -> io::Result<()>;
    fn remove(&mut self, scope: &Scope, key: &str) -> io::Result<()>;
}
