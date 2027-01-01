//! Trusted in-process plugins. The catalog is local to an authorized host scope.
//! The host registers implementations, and the deployment chooses instances.
use crate::registry::{Deployment, Instance, PlanError, Registry, StartError};
use std::{any::Any, collections::BTreeMap, io, marker::PhantomData, sync::Arc};

/// A shared API crate defines the name, exact version and Rust interface together.
pub struct Contract<T: ?Sized> {
    name: &'static str,
    version: u32,
    marker: PhantomData<fn(&T)>,
}

impl<T: ?Sized> Contract<T> {
    pub const fn new(name: &'static str, version: u32) -> Self {
        Self {
            name,
            version,
            marker: PhantomData,
        }
    }
}

struct Export {
    version: u32,
    value: Box<dyn Any + Send + Sync>,
}

/// Owned by the registry. Dropping an instance releases its exported handles.
#[derive(Default)]
pub struct Exports(BTreeMap<&'static str, Export>);

impl Exports {
    pub fn provide<T: ?Sized + Send + Sync + 'static>(
        &mut self,
        contract: Contract<T>,
        value: Arc<T>,
    ) -> io::Result<()> {
        if self.0.contains_key(contract.name) {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, contract.name));
        }
        self.0.insert(
            contract.name,
            Export {
                version: contract.version,
                value: Box::new(value),
            },
        );
        Ok(())
    }

    fn get<T: ?Sized + 'static>(&self, contract: &Contract<T>) -> Option<&Arc<T>> {
        let export = self.0.get(contract.name)?;
        if export.version != contract.version {
            return None;
        }
        export.value.downcast_ref()
    }
}

/// Mount-time access to declared, required services only.
pub struct Context<'a> {
    pub instance: &'a Instance,
    required: BTreeMap<&'a str, &'a Exports>,
}

impl Context<'_> {
    pub fn require<T: ?Sized + 'static>(&self, contract: Contract<T>) -> io::Result<Arc<T>> {
        self.required
            .get(contract.name)
            .and_then(|provider| provider.get(&contract))
            .cloned()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "missing or incompatible required service {} v{}",
                        contract.name, contract.version
                    ),
                )
            })
    }
}

/// Configuration belongs to the registered factory. Bind a different factory
/// per scope or use the trusted instance ID to select a configuration.
pub trait Plugin {
    fn id(&self) -> &'static str;
    fn mount(&self, context: Context<'_>) -> io::Result<Exports>;
}

#[derive(Debug)]
pub enum HostError {
    Plan(PlanError),
    Unregistered(String),
    Start(StartError<io::Error>),
}

#[derive(Default)]
pub struct Catalog(BTreeMap<&'static str, Box<dyn Plugin>>);

impl Catalog {
    pub fn register(&mut self, plugin: impl Plugin + 'static) -> io::Result<()> {
        let id = plugin.id();
        if self.0.contains_key(id) {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, id));
        }
        self.0.insert(id, Box::new(plugin));
        Ok(())
    }

    /// Resolve and verify all implementation IDs before opening any resources.
    pub fn start(&self, deployment: Deployment) -> Result<Registry<Exports>, HostError> {
        for instance in &deployment.instances {
            if !self.0.contains_key(instance.plugin.as_str()) {
                return Err(HostError::Unregistered(instance.plugin.clone()));
            }
        }
        let plan = deployment.resolve().map_err(HostError::Plan)?;
        plan.start(|instance, required| {
            let exports = self.0[instance.plugin.as_str()].mount(Context { instance, required })?;
            if exports.0.len() != instance.provides.len()
                || instance.provides.iter().any(|(name, version)| {
                    exports.0.get(name.as_str()).map(|e| e.version) != Some(version.get())
                })
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "exports differ from deployment",
                ));
            }
            Ok(exports)
        })
        .map_err(HostError::Start)
    }
}

impl Registry<Exports> {
    /// The host supplies the caller ID. A lookup cannot outlive a registry borrow.
    pub fn lookup<T: ?Sized + 'static>(&self, consumer: &str, contract: Contract<T>) -> Option<&T> {
        self.service(consumer, contract.name)?
            .get(&contract)
            .map(Arc::as_ref)
    }
}
