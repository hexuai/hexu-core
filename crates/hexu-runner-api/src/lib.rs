//! Process continuity contracts. The runner probes hosts and performs restores.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CheckpointKind {
    CriuProcessTree,
    VirtualMachine,
    ProviderSnapshot,
}

/// Persistent identity independent of boot ID and operating system PID.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRef {
    pub checkpoint_id: String,
    pub execution_id: String,
    pub source_host_id: String,
    pub generation: u64,
    pub kind: CheckpointKind,
}

/// Probe one tree and destination. Unknown capabilities default to false.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CriuPreflight {
    pub source_dump_supported: bool,
    pub target_restore_supported: bool,
    pub kernel_and_cpu_compatible: bool,
    pub isolated_tree: bool,
    pub descriptors_restorable: bool,
    pub filesystem_consistent: bool,
    pub identity_and_mounts_mapped: bool,
    pub exclusive_ownership_available: bool,
    pub protected_storage_available: bool,
    pub cross_host_transfer_allowed: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Blocker {
    SourceDump,
    TargetRestore,
    Platform,
    ProcessBoundary,
    ExternalResources,
    Filesystem,
    HostMapping,
    Ownership,
    Storage,
    Transfer,
    MissingHost,
}

impl CriuPreflight {
    /// Eligibility only. Recheck after reboot and before activation.
    pub fn blockers(&self, source: &str, target: &str) -> Vec<Blocker> {
        use Blocker::*;
        [
            (
                !source.trim().is_empty() && !target.trim().is_empty(),
                MissingHost,
            ),
            (self.source_dump_supported, SourceDump),
            (self.target_restore_supported, TargetRestore),
            (self.kernel_and_cpu_compatible, Platform),
            (self.isolated_tree, ProcessBoundary),
            (self.descriptors_restorable, ExternalResources),
            (self.filesystem_consistent, Filesystem),
            (self.identity_and_mounts_mapped, HostMapping),
            (self.exclusive_ownership_available, Ownership),
            (self.protected_storage_available, Storage),
            (
                source == target || self.cross_host_transfer_allowed,
                Transfer,
            ),
        ]
        .into_iter()
        .filter_map(|(ok, reason)| (!ok).then_some(reason))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reboot_and_transfer_have_distinct_requirements() {
        let mut checks = CriuPreflight {
            source_dump_supported: true,
            target_restore_supported: true,
            kernel_and_cpu_compatible: true,
            isolated_tree: true,
            descriptors_restorable: true,
            filesystem_consistent: true,
            identity_and_mounts_mapped: true,
            exclusive_ownership_available: true,
            protected_storage_available: true,
            cross_host_transfer_allowed: false,
        };
        assert!(checks.blockers("lab", "lab").is_empty());
        assert_eq!(checks.blockers("lab", "remote"), [Blocker::Transfer]);
        checks.cross_host_transfer_allowed = true;
        assert!(checks.blockers("lab", "remote").is_empty());
        checks.descriptors_restorable = false;
        checks.exclusive_ownership_available = false;
        assert_eq!(
            checks.blockers("lab", "remote"),
            [Blocker::ExternalResources, Blocker::Ownership]
        );
    }
    #[test]
    fn unknown_hosts_and_unprobed_resources_block_restore() {
        let blockers = CriuPreflight::default().blockers("", "");
        assert!(blockers.contains(&Blocker::MissingHost));
        assert!(blockers.contains(&Blocker::Platform));
        assert!(blockers.contains(&Blocker::ProcessBoundary));
        assert!(blockers.contains(&Blocker::Storage));
    }
}
