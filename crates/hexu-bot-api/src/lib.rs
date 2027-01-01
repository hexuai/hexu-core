//! Bot contracts. Adapters supply verified identity separately from untrusted content.
use hexu_domain::Origin;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::num::NonZeroU32;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BotId {
    pub tenant: String,
    pub bot: String,
}

/// Stable local account binding. Never put credentials in a route.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Channel {
    pub bot: BotId,
    pub connector: String,
    pub account: String,
    pub conversation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThreadKey {
    pub channel: Channel,
    pub thread_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeliveryKey {
    pub channel: Channel,
    pub event_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriggerEvent<T> {
    pub thread: ThreadKey,
    pub event_id: String,
    pub sender_id: String,
    pub payload: T,
}

impl<T> TriggerEvent<T> {
    pub fn delivery_key(&self) -> DeliveryKey {
        DeliveryKey {
            channel: self.thread.channel.clone(),
            event_id: self.event_id.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerTarget {
    Local,
    Worktree {
        workspace_id: String,
    },
    Adapter {
        adapter_id: String,
        profile_id: String,
    },
    Remote {
        origin: Origin,
    },
    Provider {
        connection_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct ToolBinding {
    pub connection_id: String,
    pub account_id: String,
    pub tool: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BotGrant {
    pub tools: BTreeSet<ToolBinding>,
    pub workspaces: BTreeSet<String>,
    pub max_concurrency: NonZeroU32,
    pub daily_token_limit: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BotProfile {
    pub id: BotId,
    pub instructions: String,
    pub provider: String,
    pub model: String,
    pub target: WorkerTarget,
    pub grant: BotGrant,
}

/// A request for approval is distinct from an approved outbound action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelMessage {
    Reply(String),
    ApprovalRequest { action_id: String, preview: String },
}

/// The host authorizes each dispatch and persists the outbox ID before sending.
pub trait ChannelAdapter {
    type Error;
    fn deliver(
        &self,
        thread: &ThreadKey,
        outbox_id: &str,
        message: ChannelMessage,
    ) -> impl std::future::Future<Output = Result<String, Self::Error>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_and_distinct_messages_in_one_thread() {
        let mut event = TriggerEvent {
            thread: ThreadKey {
                channel: Channel {
                    bot: BotId {
                        tenant: "a".into(),
                        bot: "briefing".into(),
                    },
                    connector: "mail".into(),
                    account: "work".into(),
                    conversation: "inbox".into(),
                },
                thread_id: "subject".into(),
            },
            event_id: "one".into(),
            sender_id: "user".into(),
            payload: (),
        };
        let original = event.clone();
        assert_eq!(original.delivery_key(), event.delivery_key());
        event.event_id = "two".into();
        assert_eq!(event.thread, original.thread);
        assert_ne!(event.delivery_key(), original.delivery_key());
        event.event_id = "one".into();
        event.thread.channel.account = "personal".into();
        assert_ne!(event.delivery_key(), original.delivery_key());
        event.thread.channel.account = "work".into();
        event.thread.channel.bot.tenant = "b".into();
        assert_ne!(event.delivery_key(), original.delivery_key());
    }
}

/// Each item names a deployment-approved profile. Secrets are references only.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    Trigger(String),
    Receive(String),
    Reply(String),
    DirectMessages,
    GroupChannels,
    Memory(String),
    MemoryCheckpoint,
    Tool(ToolBinding),
    SecretRef(String),
    ApprovalPolicy(String),
    Budget(String),
    Worker(String),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OptIns {
    pub enabled: bool,
    pub features: BTreeSet<Feature>,
}

impl OptIns {
    /// A feature gate, never a substitute for live grants and resource checks.
    pub fn allows(&self, requested: &Self, feature: &Feature) -> bool {
        self.enabled
            && requested.enabled
            && self.features.contains(feature)
            && requested.features.contains(feature)
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;
    #[test]
    fn both_sides_must_opt_in() {
        let mut deployment = OptIns {
            enabled: true,
            features: BTreeSet::from([Feature::DirectMessages]),
        };
        let mut bot = OptIns::default();
        assert!(!deployment.allows(&bot, &Feature::DirectMessages));
        bot.enabled = true;
        bot.features
            .extend([Feature::DirectMessages, Feature::GroupChannels]);
        assert!(deployment.allows(&bot, &Feature::DirectMessages));
        assert!(!deployment.allows(&bot, &Feature::GroupChannels));
        deployment.enabled = false;
        assert!(!deployment.allows(&bot, &Feature::DirectMessages));
    }
}
