use serde::{Deserialize, Serialize};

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
