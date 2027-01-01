use hexu_plugin_api::adapters::{Client::*, Server::*, *};
use serde_json::Value;
use std::{fs, path::Path};

#[test]
#[ignore = "requires sibling hexu checkout"]
fn umbrella_examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../hexu/examples/plugins");
    for (name, client, server) in [
        ("build-monitor", Some(Hexu), Some(TypeScript)),
        (
            "external-repo-starter/hexu-plugin",
            Some(Hexu),
            Some(TypeScript),
        ),
        ("focus-timer", Some(Paseo), Some(TypeScript)),
        ("snippet-vault", Some(ManagerBridge), Some(TypeScript)),
        ("workspace-checklist", Some(Hexu), Some(TypeScript)),
        ("wasm-ui-rust", Some(Client::WasmV1), None),
        ("wasm-server-c", None, Some(Server::WasmV1)),
        ("hexu-ui-notes", Some(Hexu), Some(TypeScript)),
        ("dual-client-bookmarks", Some(Hexu), Some(TypeScript)),
        ("paseo-notes", Some(Paseo), Some(TypeScript)),
        ("dsh-notes", Some(Dsh), Some(TypeScript)),
        ("wasm-poc", Some(Client::WasmV1), Some(Server::WasmV1)),
        ("wasm-ui-c", Some(Client::WasmV1), None),
        ("wasm-server-rust", None, Some(Server::WasmV1)),
    ] {
        let dir = root.join(name);
        let read = |path: &str| {
            serde_json::from_slice::<Value>(&fs::read(dir.join(path)).unwrap()).unwrap()
        };
        let manifest = read("paseo-plugin.json");
        let package = if dir.join("package.json").is_file() {
            read("package.json")
        } else {
            Value::Null
        };
        let files: Vec<_> = [
            "index.hexu.tsx",
            "index.client.tsx",
            "index.server.ts",
            "lib/client.js",
        ]
        .into_iter()
        .filter(|p| dir.join(p).is_file())
        .collect();
        assert_eq!(
            discover(&manifest, &package, &files).unwrap(),
            Roles { client, server },
            "{name}"
        );
    }
}
