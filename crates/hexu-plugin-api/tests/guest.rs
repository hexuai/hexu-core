use hexu_plugin_api::{
    adapters::{Client, Server},
    guest::{Adapter, DshCall, GUEST, Guest, Guests, Role},
    host::{Catalog, Context, Exports, Plugin},
    registry::{Deployment, PlanError},
};
use serde_json::{Value, json};
use std::{io, sync::Arc};

struct TestAdapter(Role);
struct Echo(String);
impl Guest for Echo {
    fn exchange(&self, message: Value) -> io::Result<Value> {
        Ok(json!([self.0, message]))
    }
}
impl Adapter for TestAdapter {
    fn open(&self, id: &str) -> io::Result<Arc<dyn Guest>> {
        Ok(Arc::new(Echo(id.to_owned())))
    }
}
impl Plugin for TestAdapter {
    fn id(&self) -> &'static str {
        self.0.service()
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(self.0.contract(), Arc::new(TestAdapter(self.0)))?;
        Ok(exports)
    }
}

#[test]
fn adapter_is_required_until_its_guest_detaches() -> io::Result<()> {
    for role in [
        Role::Ui(Client::Dsh),
        Role::Ui(Client::Paseo),
        Role::Ui(Client::WasmV1),
        Role::Server(Server::TypeScript),
        Role::Server(Server::WasmV1),
    ] {
        let mut catalog = Catalog::default();
        let mut guests = Guests::default();
        let mut profile: Deployment = serde_json::from_value(json!({"instances":[
            {"id":"loader","plugin":role.service(),"provides":{(role.service()):1}},
            {"id":"host","plugin":"observer","needs":{"plugin.guest":{"version":1,"provider":"notes"}}}
        ]}))?;
        profile
            .instances
            .push(guests.bind("notes".into(), role, None)?);
        catalog.register(TestAdapter(role))?;
        catalog.register(guests)?;
        catalog.register(Observer)?;
        let mut registry = catalog.start(profile).unwrap();
        assert_eq!(
            registry
                .lookup("host", GUEST)
                .unwrap()
                .exchange(json!(42))?,
            json!(["notes", 42])
        );
        assert!(!registry.unload("loader"));
        assert!(registry.unload("host") && registry.unload("notes") && registry.unload("loader"));
    }
    Ok(())
}
struct Observer;
impl Plugin for Observer {
    fn id(&self) -> &'static str {
        "observer"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        Ok(Exports::default())
    }
}

#[test]
fn wasm_ui_and_script_server_do_not_satisfy_wasm_server() {
    let mut guests = Guests::default();
    let mut profile: Deployment = serde_json::from_value(json!({"instances":[
        {"id":"ui","plugin":"wasmi","provides":{"adapter.ui.wasm-v1":1}},
        {"id":"scripts","plugin":"compat","provides":{"adapter.server.paseo":1}}
    ]}))
    .unwrap();
    profile.instances.push(
        guests
            .bind("server".into(), Role::Server(Server::WasmV1), None)
            .unwrap(),
    );
    assert!(
        matches!(profile.resolve(),Err(PlanError::Missing{service,..}) if service=="adapter.server.wasm-v1")
    );
}

#[test]
fn dsh_notes_uses_the_paseo_rpc_shapes() {
    let ops = [json!({"op":"set","path":["limit"],"value":5})];
    assert_eq!(
        DshCall::ReadSettings.rpc("dsh-notes"),
        ("dsh.settings.read", json!({"id":"dsh-notes"}))
    );
    assert_eq!(
        DshCall::MutateSettings(&ops).rpc("dsh-notes"),
        ("dsh.settings.mutate", json!({"id":"dsh-notes","ops":ops}))
    );
    assert_eq!(
        DshCall::Fetch {
            url: "/notes",
            method: "GET",
            body: None
        }
        .rpc("dsh-notes"),
        (
            "dsh.fetch",
            json!({"url":"/notes","method":"GET","body":null})
        )
    );
}
