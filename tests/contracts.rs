#![cfg(feature = "paseo")]
use hexu_core::{
    SETTINGS,
    paseo::{Frame, workspace_subscription},
};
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

#[test]
fn mobile_hello_does_not_advertise_unrequested_capabilities() {
    for os in ["ios", "android"] {
        let hello = hexu_core::paseo::hello(
            "device",
            hexu_core::paseo::ClientType::Mobile,
            os,
            Default::default(),
        );
        assert_eq!(
            hello,
            json!({"type":"hello","clientId":"device","protocolVersion":1,
            "clientType":"mobile","clientInfo":{"platform":os},"capabilities":{}})
        );
    }
}

#[test]
fn local_frame_headers_are_bounded_and_little_endian() {
    use hexu_core::tp3::*;
    assert_eq!(encode(Kind::Binary, 513).unwrap(), [2, 1, 2, 0, 0]);
    assert_eq!(decode([4, 0, 0, 0, 0]).unwrap(), (Kind::Close, 0));
    assert_eq!(
        decode(encode(Kind::RawBinary, MAX_FRAME_BYTES).unwrap()).unwrap(),
        (Kind::RawBinary, MAX_FRAME_BYTES)
    );
    assert!(encode(Kind::Text, usize::MAX).is_err());
    assert!(decode([1, 1, 0, 0, 2]).is_err());
    assert!(decode([0; 5]).is_err());
}
