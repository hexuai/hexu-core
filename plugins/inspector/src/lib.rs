//! Read-only operator view of one authorized registry snapshot.
use hexu_plugin_api::{
    host::{Context, Contract, Exports, Plugin},
    registry::InstanceStatus,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    sync::Arc,
};

pub struct Inspector;
pub const INSPECT: Contract<dyn Inspect> = Contract::new("inspection.report", 1);
pub trait Inspect: Send + Sync {
    fn report(&self, instances: Vec<InstanceStatus>) -> Report;
}
impl Plugin for Inspector {
    fn id(&self) -> &'static str {
        "inspector"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(INSPECT, Arc::new(Inspector))?;
        Ok(exports)
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: u32,
    pub instances: Vec<InstanceStatus>,
    pub impact: BTreeMap<String, Impact>,
}

#[derive(Debug, Default, Serialize)]
pub struct Impact {
    pub required_by: BTreeSet<String>,
    pub optional_by: BTreeSet<String>,
    /// Required consumers, including transitive ones, in safe review order.
    /// Pins and leases still require independent checks.
    pub review_order: Vec<String>,
    pub can_unload: bool,
}

impl Inspect for Inspector {
    fn report(&self, instances: Vec<InstanceStatus>) -> Report {
        let mut impact: BTreeMap<_, _> = instances
            .iter()
            .map(|i| (i.id.clone(), Impact::default()))
            .collect();
        for consumer in &instances {
            for binding in consumer.needs.values() {
                let Some(provider) = binding.provider.as_ref().and_then(|p| impact.get_mut(p))
                else {
                    continue;
                };
                let set = if binding.optional {
                    &mut provider.optional_by
                } else {
                    &mut provider.required_by
                };
                set.insert(consumer.id.clone());
            }
        }
        for instance in &instances {
            let mut affected = BTreeSet::new();
            let mut pending = vec![instance.id.as_str()];
            while let Some(id) = pending.pop() {
                for next in &impact[id].required_by {
                    if affected.insert(next.as_str()) {
                        pending.push(next);
                    }
                }
            }
            let review_order = instances
                .iter()
                .rev()
                .filter(|i| affected.contains(i.id.as_str()))
                .map(|i| i.id.clone())
                .collect();
            let item = impact.get_mut(&instance.id).unwrap();
            item.review_order = review_order;
            item.can_unload =
                !instance.pinned && instance.leases == 0 && item.required_by.is_empty();
        }
        Report {
            version: 1,
            instances,
            impact,
        }
    }
}

impl Report {
    pub fn html(&self) -> serde_json::Result<String> {
        // Prevent package metadata from terminating the inert JSON element.
        let json = serde_json::to_string(self)?.replace('<', "\\u003c");
        Ok(include_str!("report.html").replace("REPORT_DATA", &json))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexu_plugin_api::registry::Deployment;

    #[test]
    fn snapshot_tracks_impact_pins_lease_expiry_and_revoked_grants() {
        let deployment: Deployment =
            serde_json::from_str(include_str!("../../../fixtures/storage.json")).unwrap();
        let mut registry = deployment
            .resolve()
            .unwrap()
            .start(|_, _| Ok::<_, ()>(()))
            .unwrap();
        let lease = registry.acquire("preview", "private resource").unwrap();
        let report = Inspector
            .report(registry.inspect(|id| (id == "assistant").then(|| ["read".into()].into())));
        assert_eq!(
            report.impact["notes"].review_order,
            ["assistant", "memory", "documents"]
        );
        assert!(!report.impact["acl"].can_unload);
        assert!(!report.impact["preview"].can_unload);
        let assistant = report
            .instances
            .iter()
            .find(|i| i.id == "assistant")
            .unwrap();
        assert!(assistant.grants.as_ref().unwrap().contains("read"));
        assert!(!assistant.needs["channel"].available);
        assert!(!report.html().unwrap().contains("private resource"));
        drop(lease);
        let report = Inspector.report(registry.inspect(|_| Some(BTreeSet::new())));
        assert!(report.impact["preview"].can_unload);
        assert!(
            report
                .instances
                .iter()
                .all(|i| i.grants.as_ref().unwrap().is_empty())
        );
        assert!(registry.unload("preview"));
        let report = Inspector.report(registry.inspect(|_| None));
        assert!(!report.impact.contains_key("preview"));
        assert!(report.impact["cache"].can_unload);
    }

    #[test]
    fn optional_provider_can_drain_and_metadata_is_inert() {
        let deployment: Deployment =
            serde_json::from_str(include_str!("../../../fixtures/deployment.json")).unwrap();
        let mut registry = deployment
            .resolve()
            .unwrap()
            .start(|_, _| Ok::<_, ()>(()))
            .unwrap();
        assert!(registry.begin_drain("search"));
        let report = Inspector.report(registry.inspect(|_| Some(["</script><div>".into()].into())));
        assert!(report.impact["search"].optional_by.contains("memory"));
        assert!(report.impact["search"].can_unload);
        assert!(
            report
                .instances
                .iter()
                .find(|i| i.id == "search")
                .unwrap()
                .draining
        );
        assert!(
            !report
                .instances
                .iter()
                .find(|i| i.id == "memory")
                .unwrap()
                .needs["search"]
                .available
        );
        assert!(!report.html().unwrap().contains("</script><div>"));
    }
}
