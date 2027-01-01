use hexu_plugin_api::{
    lifecycle::Blocker,
    registry::{Deployment, LeaseError, PlanError, Registry},
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

fn example() -> Deployment {
    serde_json::from_str(include_str!("../../../fixtures/deployment.json")).unwrap()
}

fn mount(deployment: Deployment) -> Registry<String> {
    deployment
        .resolve()
        .unwrap()
        .start(|instance, _| Ok::<_, ()>(instance.id.clone()))
        .unwrap()
}

fn deployment(instances: Value) -> Deployment {
    serde_json::from_value(json!({"instances":instances})).unwrap()
}

#[test]
fn order_and_providers_are_independent_of_input_order() {
    let plan = example().resolve().unwrap();
    let mut reversed = example();
    reversed.instances.reverse();
    assert_eq!(
        plan.startup_order(),
        reversed.resolve().unwrap().startup_order()
    );
    let mut registry = plan
        .start(|instance, deps| {
            match instance.id.as_str() {
                "memory" => {
                    assert_eq!(deps.len(), 2);
                    assert_eq!(deps["records"], "store");
                    assert_eq!(deps["authorize"], "policy");
                }
                "triage" => assert!(!deps.contains_key("memory")),
                "assistant" | "manager" => assert_eq!(deps["memory"], "memory"),
                _ => assert!(deps.is_empty()),
            }
            Ok::<_, ()>(instance.id.clone())
        })
        .unwrap();
    assert!(registry.service("triage", "memory").is_none());
    assert_eq!(registry.service("memory", "search").unwrap(), "search");
    assert_eq!(
        registry.blockers("memory"),
        [
            Blocker::RequiredBy("assistant"),
            Blocker::RequiredBy("manager")
        ]
    );
    assert!(!registry.begin_drain("memory"));
    assert!(!registry.unload("memory"));
    assert!(registry.unload("manager"));
    assert!(registry.unload("assistant"));
    assert!(registry.unload("memory"));
    assert!(registry.unload("store"));
    assert!(registry.service("triage", "authorize").is_some());
    assert!(registry.unload("triage"));
    assert_eq!(registry.blockers("policy"), [Blocker::Pinned]);
    assert!(!registry.unload("policy"));
    assert!(!registry.unload("absent"));
}

#[test]
fn optional_provider_drains_without_stopping_consumer() {
    let mut r = mount(example());
    let lease = r.acquire("search", "query").unwrap();
    assert_eq!(
        r.acquire("search", "query").unwrap_err(),
        LeaseError::Duplicate
    );
    assert!(r.begin_drain("search"));
    assert!(r.service("memory", "search").is_none());
    assert!(r.service("manager", "memory").is_some());
    assert_eq!(
        r.acquire("search", "another").unwrap_err(),
        LeaseError::NotAvailable
    );
    assert!(r.cancel_drain("search"));
    assert!(r.service("memory", "search").is_some());
    assert!(r.begin_drain("search"));
    let other = lease.clone();
    drop(lease);
    assert_eq!(r.blockers("search"), [Blocker::Lease("query")]);
    assert!(!r.unload("search"));
    drop(other);
    assert!(r.unload("search"));
    assert!(r.service("memory", "search").is_none());
    assert_eq!(
        r.acquire("search", "query").unwrap_err(),
        LeaseError::NotAvailable
    );
}

#[test]
fn exact_version_and_explicit_selection_are_enforced() {
    let mut rows = json!([
        {"plugin":"store","id":"a","provides":{"records":1}},
        {"plugin":"store","id":"b","provides":{"records":1}},
        {"plugin":"store","id":"c","provides":{"records":2}},
        {"plugin":"memory","id":"reader","needs":{"records":{"version":1}}}
    ]);
    let error = deployment(rows.clone()).resolve().unwrap_err();
    assert!(matches!(error,PlanError::Ambiguous{candidates,..} if candidates==["a","b"]));
    rows[3]["needs"]["records"]["provider"] = json!("c");
    assert!(matches!(
        deployment(rows.clone()).resolve(),
        Err(PlanError::Missing { .. })
    ));
    rows[3]["needs"]["records"]["version"] = json!(2);
    assert_eq!(
        mount(deployment(rows))
            .service("reader", "records")
            .unwrap(),
        "c"
    );
}

#[test]
fn scope_is_per_registry_and_optional_means_optional() {
    let mut first = mount(example());
    let mut second = example();
    second.instances.retain(|i| i.id != "search");
    let mut second = mount(second);
    assert!(second.service("memory", "search").is_none());
    assert!(first.service("memory", "search").is_some());
    let _lease = second.acquire("manager", "run").unwrap();
    assert!(first.unload("manager"));
    assert!(!second.unload("manager"));
}

#[test]
fn cycles_report_the_closed_path_without_unrelated_consumers() {
    let rows = json!([
        {"plugin":"p","id":"a","needs":{"b":{"version":1}}},
        {"plugin":"p","id":"b","provides":{"b":1},"needs":{"c":{"version":1}}},
        {"plugin":"p","id":"c","provides":{"c":1},"needs":{"b":{"version":1}}}
    ]);
    assert!(matches!(deployment(rows).resolve(),Err(PlanError::Cycle(ids)) if ids==["b","c","b"]));
}

#[test]
fn invalid_profiles_are_rejected_before_activation() {
    let mut bad = example();
    bad.pins.insert("missing".into());
    assert!(matches!(bad.resolve(), Err(PlanError::UnknownPin(_))));
    let mut dup = example();
    dup.instances[1].id = "policy".into();
    assert!(matches!(
        dup.resolve(),
        Err(PlanError::DuplicateInstance(_))
    ));
    assert!(
        serde_json::from_value::<Deployment>(json!({"instances":[
            {"id":"a","plugin":"p","pinned":true}
        ]}))
        .is_err()
    );
    assert!(
        serde_json::from_value::<Deployment>(json!({"instances":[
            {"id":"a","plugin":"p","provides":{"service":0}}
        ]}))
        .is_err()
    );
}

#[test]
fn failed_start_drops_only_the_mounted_prefix_in_reverse() {
    struct Handle(String, Rc<RefCell<Vec<String>>>);
    impl Drop for Handle {
        fn drop(&mut self) {
            self.1.borrow_mut().push(self.0.clone());
        }
    }
    let disposed = Rc::new(RefCell::new(Vec::new()));
    let plan = example().resolve().unwrap();
    let mut expected = plan
        .startup_order()
        .iter()
        .take_while(|id| *id != "manager")
        .cloned()
        .collect::<Vec<_>>();
    expected.reverse();
    let result = plan.start(|instance, _| {
        if instance.id == "manager" {
            return Err("not ready");
        }
        Ok(Handle(instance.id.clone(), disposed.clone()))
    });
    assert!(matches!(result,Err(e) if e.instance=="manager" && e.cause=="not ready"));
    assert_eq!(*disposed.borrow(), expected);
}
