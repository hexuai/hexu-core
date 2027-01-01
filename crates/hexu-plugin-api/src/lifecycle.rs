//! Read-only unload checks over one resolved deployment graph.
//! The host owns this snapshot and must serialize changes with detach.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct ActiveInstance {
    pub pinned: bool,
    /// Resolved provider instance IDs, including scope. Optional lookups are excluded.
    pub required: BTreeSet<String>,
    /// Opaque IDs of live resources that cannot yet detach.
    pub leases: BTreeSet<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Blocker<'a> {
    Unknown,
    Pinned,
    RequiredBy(&'a str),
    Lease(&'a str),
}

pub fn blockers<'a>(active: &'a BTreeMap<String, ActiveInstance>, id: &str) -> Vec<Blocker<'a>> {
    let Some(instance) = active.get(id) else {
        return vec![Blocker::Unknown];
    };
    let mut reasons = Vec::new();
    if instance.pinned {
        reasons.push(Blocker::Pinned);
    }
    for (consumer, dependency) in active {
        if dependency.required.contains(id) {
            reasons.push(Blocker::RequiredBy(consumer));
        }
    }
    reasons.extend(instance.leases.iter().map(|s| Blocker::Lease(s)));
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cannot_unload_until_every_blocker_clears() {
        let mut active = BTreeMap::from([
            (
                "memory".into(),
                ActiveInstance {
                    pinned: true,
                    leases: BTreeSet::from(["write".into()]),
                    ..Default::default()
                },
            ),
            (
                "bot".into(),
                ActiveInstance {
                    required: BTreeSet::from(["memory".into()]),
                    ..Default::default()
                },
            ),
        ]);
        assert_eq!(
            blockers(&active, "memory"),
            [
                Blocker::Pinned,
                Blocker::RequiredBy("bot"),
                Blocker::Lease("write")
            ]
        );
        active.remove("bot");
        let memory = active.get_mut("memory").unwrap();
        memory.pinned = false;
        memory.leases.clear();
        assert!(blockers(&active, "memory").is_empty());
        assert_eq!(blockers(&active, "missing"), [Blocker::Unknown]);
    }
}
