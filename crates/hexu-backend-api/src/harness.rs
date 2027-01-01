//! Harness identity, execution ownership and transport are independent.
use super::{Origin, Support};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "owner",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Environment {
    /// Local, user-operated remote or hosted Hexu worker.
    Hexu {
        origin: Origin,
        environment_id: String,
        worker_adapter: String,
    },
    /// A service outside the Hexu runner's process domain.
    Provider {
        connection_id: String,
        environment_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionBinding {
    pub session_id: String,
    pub execution_id: String,
    pub generation: u64,
    pub parent_execution_id: Option<String>,
    pub harness: String,
    pub adapter: String,
    pub environment: Environment,
    pub native_handle: String,
    /// Explicitly negotiated per account, environment and generation.
    pub capabilities: BTreeMap<String, Support>,
}

impl ExecutionBinding {
    pub fn support(&self, operation: &str) -> Support {
        self.capabilities
            .get(operation)
            .copied()
            .unwrap_or(Support::Unsupported)
    }

    /// Only the tree owner may attempt runner preflight. This does not
    /// establish actual checkpoint eligibility or permission.
    pub fn can_probe_criu(&self) -> bool {
        matches!(self.environment, Environment::Hexu { .. })
            && self.support("checkpoint.criu") != Support::Unsupported
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ownership_is_independent_of_harness() {
        let mut job = ExecutionBinding {
            session_id: "s".into(),
            execution_id: "remote".into(),
            generation: 2,
            parent_execution_id: Some("launcher".into()),
            harness: "custom".into(),
            adapter: "api".into(),
            environment: Environment::Provider {
                connection_id: "acct".into(),
                environment_id: "cloud".into(),
            },
            native_handle: "job".into(),
            capabilities: [("checkpoint.criu".into(), Support::Native)].into(),
        };
        assert!(!job.can_probe_criu());
        assert_eq!(job.support("terminal.attach"), Support::Unsupported);
        job.environment = Environment::Hexu {
            origin: Origin {
                backend: "hexu".into(),
                host_id: "remote".into(),
            },
            environment_id: "vm".into(),
            worker_adapter: "custom".into(),
        };
        assert!(job.can_probe_criu());
        job.capabilities.clear();
        assert!(!job.can_probe_criu());
    }
}
