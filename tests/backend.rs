use hexu_core::{backend::*, capability_scope::CapabilityScope};
use serde_json::{Value, json};

fn adapter(backend: &str, host: &str) -> Handshake {
    serde_json::from_value(json!({
        "apiVersion":1,"backend":backend,"hostId":host,
        "capabilities":{"agents.message":"native","conversation.history":"adapted",
        "usage.reports":"host-provided","future":"unknown"}
    }))
    .unwrap()
}

#[test]
fn concurrent_routes_and_reconnections_are_isolated() {
    let mut routes = Routes::default();
    let a = routes.connect(adapter("paseo", "lab"), 1).unwrap();
    let b = routes.connect(adapter("example", "lab"), 2).unwrap();
    let c = routes.connect(adapter("paseo", "remote"), 3).unwrap();
    let scope = CapabilityScope::parse(br#"{"defaultAllow":true,"capabilities":{}}"#).unwrap();
    for (expected, token) in [(1, &a), (2, &b), (3, &c)] {
        let (handle, pending, mode) = routes
            .route(token.origin(), "conversation.history", &scope)
            .unwrap();
        assert_eq!(*handle, expected);
        assert_eq!(mode, Support::Adapted);
        assert!(routes.accepts(&pending, token.origin()));
    }
    assert!(!routes.accepts(&a, b.origin()));
    let replacement = routes.connect(adapter("paseo", "lab"), 4).unwrap();
    assert!(!routes.accepts(&a, a.origin()));
    assert_eq!(routes.disconnect(&a), None);
    assert_eq!(routes.disconnect(&replacement), Some(4));
    assert!(routes.accepts(&b, b.origin()));
    assert!(routes.accepts(&c, c.origin()));
}

#[test]
fn capabilities_fail_closed_and_grants_are_rechecked() {
    let mut routes = Routes::default();
    let token = routes.connect(adapter("custom", "lab"), ()).unwrap();
    let mut bad = adapter("custom", "lab");
    bad.api_version = 2;
    assert_eq!(
        routes.connect(bad, ()).unwrap_err(),
        RouteError::UnsupportedVersion
    );
    let scope =
        CapabilityScope::parse(br#"{"defaultAllow":true,"capabilities":{"agents.message":false}}"#)
            .unwrap();
    for op in ["missing", "future"] {
        assert_eq!(
            routes.route(token.origin(), op, &scope).unwrap_err(),
            RouteError::Unsupported
        );
    }
    assert_eq!(
        routes
            .route(token.origin(), "agents.message", &scope)
            .unwrap_err(),
        RouteError::Denied
    );
    assert_eq!(
        routes
            .route(token.origin(), "usage.reports", &scope)
            .unwrap()
            .2,
        Support::HostProvided
    );
}

#[test]
fn event_preserves_native_id_and_origin() {
    let raw = json!({"backend":"custom","hostId":"lab","id":"1","timestamp":1234,"type":"backend.extension",
        "payload":{"originalType":"custom.event"}});
    let event: DaemonEvent<Value> = serde_json::from_value(raw.clone()).unwrap();
    assert_eq!(event.key.origin, adapter("custom", "lab").origin);
    assert_eq!(serde_json::to_value(event).unwrap(), raw);
}
