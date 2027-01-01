use hexu_core::{Frame, SETTINGS, workspace_subscription};
use serde_json::{Value, json};
use std::collections::HashSet;

#[test]
fn workspace_request_matches_fixture() {
    let fixture: Value = serde_json::from_str(include_str!("../fixtures/workspaces.json")).unwrap();
    let frame = workspace_subscription("example-1");
    assert_eq!(serde_json::to_value(&frame).unwrap(), fixture);
    assert_eq!(serde_json::from_value::<Frame>(fixture).unwrap(), frame);
    let Frame::Session { message } = workspace_subscription("different");
    assert_eq!(message.request_id(), Some("different"));
}

#[test]
fn future_reply_fields_survive() {
    let value = json!({"type":"session","message":{"type":"future.response","payload":{"requestId":"abc","title":"東京"},"extra":true}});
    let frame: Frame = serde_json::from_value(value.clone()).unwrap();
    let Frame::Session { message } = &frame;
    assert_eq!(message.request_id(), Some("abc"));
    assert_eq!(serde_json::to_value(frame).unwrap(), value);
}

#[test]
fn rejects_non_session_and_missing_message_type() {
    for value in [
        json!({"type":"hello"}),
        json!({"type":"session","message":{}}),
    ] {
        assert!(serde_json::from_value::<Frame>(value).is_err());
    }
}

#[test]
fn catalog_has_unique_keys_and_optional_paths() {
    let mut names = HashSet::new();
    for setting in SETTINGS.iter() {
        assert!(!setting.name.is_empty() && names.insert(&setting.name));
        assert!(!setting.description.is_empty());
    }
    assert!(
        SETTINGS
            .iter()
            .any(|s| s.name == "memory" && s.default == "80%" && s.path.is_none())
    );
    assert!(
        SETTINGS
            .iter()
            .any(|s| s.path.as_deref() == Some("daemon.git.useUgit"))
    );
}
