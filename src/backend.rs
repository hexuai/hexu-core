//! Shared routing for managed and direct connections. Process supervision belongs to the gateway.
use crate::capability_scope::CapabilityScope;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub backend: String,
    pub host_id: String,
}

/// Pair native resource, request or subscription IDs with their stable origin.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct Scoped<T> {
    #[serde(flatten)]
    pub origin: Origin,
    pub id: T,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Support {
    Native,
    Adapted,
    HostProvided,
    #[serde(other)]
    Unsupported,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handshake {
    pub api_version: u32,
    #[serde(flatten)]
    pub origin: Origin,
    #[serde(default)]
    pub capabilities: BTreeMap<String, Support>,
}

/// Normalized event after authorization and redaction. No raw native payload by default.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonEvent<T> {
    #[serde(flatten)]
    pub key: Scoped<String>,
    /// Unix milliseconds.
    pub timestamp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub payload: T,
}

/// Clone into pending requests and subscription tasks. A reconnect creates a fresh token.
#[derive(Clone, Debug)]
pub struct Connection(Arc<Handshake>);

impl Connection {
    pub fn origin(&self) -> &Origin {
        &self.0.origin
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RouteError {
    InvalidOrigin,
    UnsupportedVersion,
    Disconnected,
    Denied,
    Unsupported,
}

/// One table per caller or tenant. A can be a channel, adapter handle or service object.
pub struct Routes<A>(BTreeMap<Origin, (Connection, A)>);

impl<A> Default for Routes<A> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<A> Routes<A> {
    /// Register only after verifying identity. Invalid replacements leave the old route intact.
    pub fn connect(&mut self, hello: Handshake, adapter: A) -> Result<Connection, RouteError> {
        if hello.api_version != 1 {
            return Err(RouteError::UnsupportedVersion);
        }
        if hello.origin.host_id.trim().is_empty() || hello.origin.backend.trim().is_empty() {
            return Err(RouteError::InvalidOrigin);
        }
        let token = Connection(Arc::new(hello));
        self.0
            .insert(token.origin().clone(), (token.clone(), adapter));
        Ok(token)
    }

    /// Check the caller's current grant separately from advertised support.
    pub fn route(
        &self,
        origin: &Origin,
        capability: &str,
        scope: &CapabilityScope,
    ) -> Result<(&A, Connection, Support), RouteError> {
        if !scope.allows(capability) {
            return Err(RouteError::Denied);
        }
        let (token, adapter) = self.0.get(origin).ok_or(RouteError::Disconnected)?;
        match token.0.capabilities.get(capability).copied() {
            None | Some(Support::Unsupported) => Err(RouteError::Unsupported),
            Some(mode) => Ok((adapter, token.clone(), mode)),
        }
    }

    /// Check before applying a reply or delivering a subscription event.
    pub fn accepts(&self, token: &Connection, origin: &Origin) -> bool {
        self.0
            .get(origin)
            .is_some_and(|(active, _)| Arc::ptr_eq(&active.0, &token.0))
    }

    pub fn disconnect(&mut self, token: &Connection) -> Option<A> {
        if !self.accepts(token, token.origin()) {
            return None;
        }
        self.0.remove(token.origin()).map(|(_, adapter)| adapter)
    }
}
