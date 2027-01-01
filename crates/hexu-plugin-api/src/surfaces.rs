//! Versioned UI contributions. The client advertises placements it can render.
//! The host filters these further for each authorized instance and context.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    // Existing desktop v1 placements.
    Message,
    NewSession,
    ModelSelector,
    // Staged v1 placements require explicit host advertisement.
    CommandPalette,
    Sidebar,
    WorkspaceMenu,
    SessionMenu,
    TimelineCard,
    Inspector,
    StatusBar,
    TerminalToolbar,
    DesktopToolbar,
    Inbox,
    ShareTarget,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Contribution {
    pub slot: Slot,
    pub key: String,
}

impl Contribution {
    /// Unknown versions and placements stay hidden on older clients.
    pub fn parse(id: &str) -> Option<Self> {
        let (name, key) = id.strip_prefix("hexu.slot.v1.")?.split_once('.')?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return None;
        }
        let slot = Slot::deserialize(
            serde::de::value::StrDeserializer::<serde::de::value::Error>::new(name),
        )
        .ok()?;
        Some(Self {
            slot,
            key: key.into(),
        })
    }
}

/// Deduplicate within one instance. A placement never grants an action.
pub fn visible<'a>(
    ids: impl IntoIterator<Item = &'a str>,
    supported: &BTreeSet<Slot>,
    permitted: &BTreeSet<Slot>,
) -> BTreeSet<Contribution> {
    ids.into_iter()
        .filter_map(Contribution::parse)
        .filter(|item| supported.contains(&item.slot) && permitted.contains(&item.slot))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_compatibility_and_opt_in() {
        let ids = [
            "hexu.slot.v1.message.a",
            "hexu.slot.v1.message.a",
            "hexu.slot.v1.new_session.b",
            "hexu.slot.v1.model_selector.c",
            "hexu.slot.v1.inspector.d",
            "hexu.slot.v1.message.a.b",
            "hexu.slot.v2.message.a",
            "hexu.slot.v1.unknown.a",
        ];
        let mut desktop = BTreeSet::from([Slot::Message, Slot::NewSession, Slot::ModelSelector]);
        assert_eq!(visible(ids, &desktop, &desktop).len(), 3);
        let grants = BTreeSet::from([Slot::Inspector]);
        assert!(visible(ids, &desktop, &grants).is_empty());
        desktop.insert(Slot::Inspector);
        assert_eq!(visible(ids, &desktop, &grants).len(), 1);
        assert!(visible(ids, &desktop, &BTreeSet::new()).is_empty());
    }
}
