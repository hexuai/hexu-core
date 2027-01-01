//! Deterministic simulation of a gateway reconnect. No wall clock or sockets.
use hexu_core::{
    backend::{Handshake, Origin, RouteError, Routes, Support},
    capability_scope::CapabilityScope,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
enum Event {
    Replace(u8),
    BadHandshake,
    OldReply,
    OldClose,
}

fn simulate(schedule: &[Event]) {
    let hello = Handshake {
        api_version: 1,
        origin: Origin {
            backend: "test".into(),
            host_id: "lab".into(),
        },
        capabilities: BTreeMap::from([("history".into(), Support::Native)]),
    };
    let grants = CapabilityScope::parse(br#"{"defaultAllow":true,"capabilities":{}}"#).unwrap();
    let mut routes = Routes::default();
    routes.connect(hello.clone(), 0).unwrap();
    let (_, pending, _) = routes.route(&hello.origin, "history", &grants).unwrap();

    // The model tracks a generation number independently of the real token.
    let mut active = Some(0);
    for (tick, event) in schedule.iter().enumerate() {
        match *event {
            Event::Replace(id) => {
                routes.connect(hello.clone(), id).unwrap();
                active = Some(id);
            }
            Event::BadHandshake => {
                let mut invalid = hello.clone();
                invalid.api_version = 2;
                assert_eq!(
                    routes.connect(invalid, 3).unwrap_err(),
                    RouteError::UnsupportedVersion,
                    "tick {tick}, {schedule:?}"
                );
            }
            Event::OldReply => {
                assert_eq!(
                    routes.accepts(&pending, &hello.origin),
                    active == Some(0),
                    "tick {tick}, {schedule:?}"
                );
            }
            Event::OldClose => {
                let removed = active.take_if(|id| *id == 0);
                assert_eq!(
                    routes.disconnect(&pending),
                    removed,
                    "tick {tick}, {schedule:?}"
                );
            }
        }
        let actual = routes
            .route(&hello.origin, "history", &grants)
            .map(|(id, _, _)| *id);
        assert_eq!(
            actual,
            active.ok_or(RouteError::Disconnected),
            "tick {tick}, {schedule:?}"
        );
    }
}

fn explore(schedule: &mut [Event], tick: usize) -> usize {
    if tick == schedule.len() {
        simulate(schedule);
        return 1;
    }
    let mut runs = 0;
    for next in tick..schedule.len() {
        schedule.swap(tick, next);
        runs += explore(schedule, tick + 1);
        schedule.swap(tick, next);
    }
    runs
}

#[test]
fn late_events_never_replace_or_disconnect_the_current_route() {
    use Event::*;
    let mut schedule = [Replace(1), Replace(2), BadHandshake, OldReply, OldClose];
    assert_eq!(explore(&mut schedule, 0), 120);
}
