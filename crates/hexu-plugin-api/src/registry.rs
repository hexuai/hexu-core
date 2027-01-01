//! A host-owned service graph for one deployment scope.
//! Install only pre-authorized instances. A binding does not grant permission.
use crate::lifecycle::{self, ActiveInstance, Blocker};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::sync::{Arc, Weak};

/// The host constructs this from approved manifests and operator settings.
/// Never accept a plugin-supplied deployment or pin list.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub instances: Vec<Instance>,
    #[serde(default)]
    pub pins: BTreeSet<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub id: String,
    pub plugin: String,
    #[serde(default)]
    pub provides: BTreeMap<String, NonZeroU32>,
    #[serde(default)]
    pub needs: BTreeMap<String, Need>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    /// Exact API version, independent of the plugin package version.
    pub version: NonZeroU32,
    pub provider: Option<String>,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidName(String),
    DuplicateInstance(String),
    UnknownPin(String),
    Missing {
        consumer: String,
        service: String,
        version: NonZeroU32,
        provider: Option<String>,
    },
    Ambiguous {
        consumer: String,
        service: String,
        candidates: Vec<String>,
    },
    Cycle(Vec<String>),
}

#[derive(Debug)]
pub struct Plan {
    instances: BTreeMap<String, Instance>,
    /// Service name to provider ID, keyed by consumer.
    bindings: BTreeMap<String, BTreeMap<String, String>>,
    active: BTreeMap<String, ActiveInstance>,
    order: Vec<String>,
}

impl Deployment {
    /// Resolve the complete graph before a single plugin factory runs.
    pub fn resolve(self) -> Result<Plan, PlanError> {
        let mut instances = BTreeMap::new();
        let mut providers: BTreeMap<_, Vec<String>> = BTreeMap::new();
        for instance in self.instances {
            let id = &instance.id;
            for name in [id, &instance.plugin]
                .into_iter()
                .chain(instance.provides.keys())
                .chain(instance.needs.keys())
                .chain(
                    instance
                        .needs
                        .values()
                        .filter_map(|need| need.provider.as_ref()),
                )
            {
                if name.is_empty() || name.trim() != name || name.chars().any(char::is_control) {
                    return Err(PlanError::InvalidName(name.clone()));
                }
            }
            if instances.contains_key(id) {
                return Err(PlanError::DuplicateInstance(id.clone()));
            }
            for (name, version) in &instance.provides {
                providers
                    .entry((name.clone(), *version))
                    .or_default()
                    .push(id.clone());
            }
            instances.insert(id.clone(), instance);
        }
        for pin in &self.pins {
            if !instances.contains_key(pin) {
                return Err(PlanError::UnknownPin(pin.clone()));
            }
        }

        let mut bindings = BTreeMap::new();
        let mut required = BTreeMap::new();
        for (id, instance) in &instances {
            let mut services = BTreeMap::new();
            let mut parents = BTreeSet::new();
            for (name, need) in &instance.needs {
                let mut candidates: Vec<_> = providers
                    .get(&(name.clone(), need.version))
                    .into_iter()
                    .flatten()
                    .filter(|p| need.provider.as_ref().is_none_or(|selected| selected == *p))
                    .cloned()
                    .collect();
                match candidates.as_slice() {
                    [] if need.optional => continue,
                    [] => {
                        return Err(PlanError::Missing {
                            consumer: id.clone(),
                            service: name.clone(),
                            version: need.version,
                            provider: need.provider.clone(),
                        });
                    }
                    [provider] => {
                        services.insert(name.clone(), provider.clone());
                        if !need.optional {
                            parents.insert(provider.clone());
                        }
                    }
                    _ => {
                        candidates.sort();
                        return Err(PlanError::Ambiguous {
                            consumer: id.clone(),
                            service: name.clone(),
                            candidates,
                        });
                    }
                }
            }
            bindings.insert(id.clone(), services);
            required.insert(id.clone(), parents);
        }
        let order = startup_order(&required)?;
        let active = required
            .into_iter()
            .map(|(id, required)| {
                let pinned = self.pins.contains(&id);
                (
                    id,
                    ActiveInstance {
                        pinned,
                        required,
                        ..Default::default()
                    },
                )
            })
            .collect();
        Ok(Plan {
            instances,
            bindings,
            active,
            order,
        })
    }
}

/// Iterative ordering keeps even long dependency chains off the call stack.
fn startup_order(required: &BTreeMap<String, BTreeSet<String>>) -> Result<Vec<String>, PlanError> {
    let mut pending = required.clone();
    let mut consumers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for (id, parents) in &pending {
        if parents.is_empty() {
            ready.insert(id.clone());
        }
        for parent in parents {
            consumers
                .entry(parent.clone())
                .or_default()
                .push(id.clone());
        }
    }
    let mut order = Vec::new();
    while let Some(id) = ready.pop_first() {
        pending.remove(&id);
        for child in consumers.remove(&id).into_iter().flatten() {
            let parents = pending.get_mut(&child).unwrap();
            parents.remove(&id);
            if parents.is_empty() {
                ready.insert(child);
            }
        }
        order.push(id);
    }
    // Every remaining node has a remaining parent. Report only the loop,
    // excluding downstream consumers that could not start.
    if let Some(mut id) = pending.keys().next() {
        let mut seen = BTreeMap::new();
        let mut path = Vec::new();
        loop {
            if let Some(start) = seen.insert(id, path.len()) {
                path.push(id.clone());
                return Err(PlanError::Cycle(path.split_off(start)));
            }
            path.push(id.clone());
            id = pending[id].first().unwrap();
        }
    }
    Ok(order)
}

#[derive(Debug, PartialEq, Eq)]
pub struct StartError<E> {
    pub instance: String,
    pub cause: E,
}

impl Plan {
    pub fn startup_order(&self) -> &[String] {
        &self.order
    }

    /// Resolved service bindings for diagnostics and deployment previews.
    pub fn bindings(&self, id: &str) -> Option<&BTreeMap<String, String>> {
        self.bindings.get(id)
    }

    /// The factory sees only required bindings. Optional providers are looked up
    /// after activation. Return an owning handle that cleans up on Drop.
    pub fn start<T, E>(
        self,
        mut mount: impl FnMut(&Instance, BTreeMap<&str, &T>) -> Result<T, E>,
    ) -> Result<Registry<T>, StartError<E>> {
        let Plan {
            active,
            instances,
            bindings,
            order,
        } = self;
        let mut registry = Registry {
            instances,
            active,
            bindings,
            order,
            handles: BTreeMap::new(),
            draining: BTreeSet::new(),
            leases: BTreeMap::new(),
        };
        for id in &registry.order {
            let instance = &registry.instances[id];
            let required: BTreeMap<_, _> = registry.bindings[id]
                .iter()
                .filter(|(name, _)| !instance.needs[*name].optional)
                .map(|(name, provider)| (name.as_str(), &registry.handles[provider]))
                .collect();
            let handle = mount(instance, required).map_err(|cause| StartError {
                instance: id.clone(),
                cause,
            })?;
            registry.handles.insert(id.clone(), handle);
        }
        Ok(registry)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LeaseError {
    NotAvailable,
    Duplicate,
}

/// Hold this token for the lifetime of a task, subscription or worker.
/// It guards explicit unload. The host must outlive its tasks.
#[must_use]
#[derive(Clone, Debug)]
pub struct Lease(Arc<()>);

pub struct Registry<T> {
    instances: BTreeMap<String, Instance>,
    order: Vec<String>,
    bindings: BTreeMap<String, BTreeMap<String, String>>,
    handles: BTreeMap<String, T>,
    active: BTreeMap<String, ActiveInstance>,
    draining: BTreeSet<String>,
    leases: BTreeMap<String, BTreeMap<String, Weak<()>>>,
}

impl<T> Registry<T> {
    /// Lookup never falls back to a different provider after an unload.
    pub fn service(&self, consumer: &str, name: &str) -> Option<&T> {
        if !self.active.contains_key(consumer) || self.draining.contains(consumer) {
            return None;
        }
        let provider = self.bindings[consumer].get(name)?;
        if self.draining.contains(provider) {
            return None;
        }
        self.handles.get(provider)
    }

    pub fn acquire(&mut self, id: &str, resource: &str) -> Result<Lease, LeaseError> {
        if !self.active.contains_key(id) || self.draining.contains(id) {
            return Err(LeaseError::NotAvailable);
        }
        let leases = self.leases.entry(id.into()).or_default();
        leases.retain(|_, weak| weak.strong_count() > 0);
        if leases.contains_key(resource) {
            return Err(LeaseError::Duplicate);
        }
        let lease = Lease(Arc::new(()));
        leases.insert(resource.into(), Arc::downgrade(&lease.0));
        Ok(lease)
    }

    pub fn blockers(&mut self, id: &str) -> Vec<Blocker<'_>> {
        if let Some(instance) = self.active.get_mut(id) {
            instance.leases = self
                .leases
                .get(id)
                .into_iter()
                .flat_map(|m| m.iter())
                .filter(|(_, token)| token.strong_count() > 0)
                .map(|(key, _)| key.clone())
                .collect();
        }
        lifecycle::blockers(&self.active, id)
    }

    /// Stop accepting work while remaining leases drain. Never cascade.
    pub fn begin_drain(&mut self, id: &str) -> bool {
        if self
            .blockers(id)
            .iter()
            .any(|reason| !matches!(reason, Blocker::Lease(_)))
        {
            return false;
        }
        self.draining.insert(id.into());
        true
    }

    pub fn cancel_drain(&mut self, id: &str) -> bool {
        self.draining.remove(id)
    }

    /// Synchronous host mutation. Recheck under the same exclusive borrow as removal.
    pub fn unload(&mut self, id: &str) -> bool {
        if !self.blockers(id).is_empty() {
            return false;
        }
        self.active.remove(id);
        self.instances.remove(id);
        self.leases.remove(id);
        self.draining.remove(id);
        self.handles.remove(id);
        true
    }
}

impl<T> Drop for Registry<T> {
    fn drop(&mut self) {
        // Also rolls back the already mounted prefix on a startup failure.
        for id in self.order.iter().rev() {
            self.handles.remove(id);
        }
    }
}

/// Owned metadata for an authorized operator. Excludes handles, resource
/// names, configuration, paths, payloads and credentials.
#[derive(Debug, serde::Serialize)]
pub struct InstanceStatus {
    pub id: String,
    pub plugin: String,
    pub provides: BTreeMap<String, NonZeroU32>,
    pub needs: BTreeMap<String, BindingStatus>,
    pub pinned: bool,
    pub draining: bool,
    pub leases: usize,
    /// Host-filtered capability labels. None means unknown or withheld.
    pub grants: Option<BTreeSet<String>>,
}

#[derive(Debug, serde::Serialize)]
pub struct BindingStatus {
    pub version: NonZeroU32,
    pub optional: bool,
    pub provider: Option<String>,
    pub available: bool,
}

impl<T> Registry<T> {
    /// Only expose to a caller authorized for this whole registry scope.
    /// This snapshot cannot authorize an action. Recheck before unloading.
    pub fn inspect(
        &self,
        mut grants: impl FnMut(&str) -> Option<BTreeSet<String>>,
    ) -> Vec<InstanceStatus> {
        self.order
            .iter()
            .filter_map(|id| {
                let instance = self.instances.get(id)?;
                let needs = instance
                    .needs
                    .iter()
                    .map(|(name, need)| {
                        let provider = self.bindings[id].get(name).cloned();
                        let available = provider.as_ref().is_some_and(|p| {
                            self.active.contains_key(p) && !self.draining.contains(p)
                        });
                        (
                            name.clone(),
                            BindingStatus {
                                version: need.version,
                                optional: need.optional,
                                provider,
                                available,
                            },
                        )
                    })
                    .collect();
                Some(InstanceStatus {
                    id: id.clone(),
                    plugin: instance.plugin.clone(),
                    provides: instance.provides.clone(),
                    needs,
                    pinned: self.active[id].pinned,
                    draining: self.draining.contains(id),
                    leases: self.leases.get(id).map_or(0, |items| {
                        items
                            .values()
                            .filter(|weak| weak.strong_count() > 0)
                            .count()
                    }),
                    grants: grants(id),
                })
            })
            .collect()
    }
}
