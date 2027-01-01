//! Portable plugin identity and requested capabilities. Grants remain host-owned.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginRequirements {
    pub id: String,
    pub api_version: u32,
    pub capabilities: BTreeSet<String>,
}
pub mod adapters;
pub mod guest;
pub mod host;
pub mod lifecycle;
pub mod registry;
pub mod surfaces;
