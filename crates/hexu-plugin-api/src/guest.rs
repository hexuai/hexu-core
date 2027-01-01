//! Bind independently authorized UI and server roles to replaceable adapter services.
//! The adapter owns any runtime or IPC implementation and validated artifact inventory.
use crate::{
    adapters::{Client, Server},
    host::{Context, Contract, Exports, Plugin},
    registry::{Instance, Need},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, num::NonZeroU32, sync::Arc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Ui(Client),
    Server(Server),
}

impl Role {
    pub fn service(self) -> &'static str {
        match self {
            Self::Ui(Client::Hexu) => "adapter.ui.hexu",
            Self::Ui(Client::LegacyTpui) => "adapter.ui.tpui",
            Self::Ui(Client::Paseo) => "adapter.ui.paseo",
            Self::Ui(Client::Dsh) => "adapter.ui.dsh",
            Self::Ui(Client::ManagerBridge) => "adapter.ui.manager",
            Self::Ui(Client::WasmV1) => "adapter.ui.wasm-v1",
            Self::Server(Server::TypeScript) => "adapter.server.paseo",
            Self::Server(Server::WasmV1) => "adapter.server.wasm-v1",
        }
    }

    pub fn contract(self) -> Contract<dyn Adapter> {
        Contract::new(self.service(), 1)
    }
}

/// Host-local service. The instance ID indexes trusted package configuration.
/// Opening a guest cannot grant permissions or select another package.
pub trait Adapter: Send + Sync {
    fn open(&self, instance: &str) -> io::Result<Arc<dyn Guest>>;
}

/// The caller validates grants and schemas before dispatch. The adapter
/// enforces limits and validates guest output. Dispose resources on drop.
pub trait Guest: Send + Sync {
    fn exchange(&self, message: Value) -> io::Result<Value>;
}

pub const GUEST: Contract<dyn Guest> = Contract::new("plugin.guest", 1);

/// Register one factory per registry, with a separate instance per enabled role.
#[derive(Default)]
pub struct Guests(BTreeMap<String, Role>);

impl Guests {
    pub fn bind(
        &mut self,
        id: String,
        role: Role,
        provider: Option<String>,
    ) -> io::Result<Instance> {
        if self.0.contains_key(&id) {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, id));
        }
        self.0.insert(id.clone(), role);
        let need = Need {
            provider,
            version: NonZeroU32::MIN,
            optional: false,
        };
        Ok(Instance {
            id,
            plugin: self.id().into(),
            needs: [(role.service().into(), need)].into(),
            provides: [("plugin.guest".into(), NonZeroU32::MIN)].into(),
        })
    }
}

impl Plugin for Guests {
    fn id(&self) -> &'static str {
        "guest"
    }
    fn mount(&self, context: Context<'_>) -> io::Result<Exports> {
        let id = &context.instance.id;
        let role = self
            .0
            .get(id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "unbound guest"))?;
        let adapter = context.require(role.contract())?;
        let mut exports = Exports::default();
        exports.provide(GUEST, adapter.open(id)?)?;
        Ok(exports)
    }
}

/// Browser compatibility subset from the DSH adapter. This builds a plugin
/// RPC payload only. The target must advertise and authorize each operation.
pub enum DshCall<'a> {
    Fetch {
        url: &'a str,
        method: &'a str,
        body: Option<&'a str>,
    },
    ReadSettings,
    MutateSettings(&'a [Value]),
}
impl DshCall<'_> {
    /// Supply the package ID from the host binding, never from guest input.
    pub fn rpc(self, package_id: &str) -> (&'static str, Value) {
        match self {
            Self::Fetch { url, method, body } => {
                ("dsh.fetch", json!({"url":url,"method":method,"body":body}))
            }
            Self::ReadSettings => ("dsh.settings.read", json!({"id":package_id})),
            Self::MutateSettings(ops) => {
                ("dsh.settings.mutate", json!({"id":package_id,"ops":ops}))
            }
        }
    }
}
