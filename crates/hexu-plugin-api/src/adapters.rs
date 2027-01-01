//! Classify discovered metadata without compiling a plugin or granting access.
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    Hexu,
    LegacyTpui,
    Paseo,
    Dsh,
    ManagerBridge,
    WasmV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    TypeScript,
    WasmV1,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Roles {
    pub client: Option<Client>,
    pub server: Option<Server>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ManifestError {
    InvalidManifest,
    UnsupportedAbi,
    InvalidModule,
    NoWasmRole,
}

/// Input is the reconciled manifest and an inventory of validated package-relative
/// files. Declared WASM artifacts may still need building. Discovery is not loading.
pub fn discover(manifest: &Value, package: &Value, files: &[&str]) -> Result<Roles, ManifestError> {
    if !manifest.is_object() {
        return Err(ManifestError::InvalidManifest);
    }
    if let Some(wasm) = manifest.get("wasm") {
        if wasm["abi"].as_u64() != Some(1) {
            return Err(ManifestError::UnsupportedAbi);
        }
        for key in ["ui", "server"] {
            if let Some(module) = wasm.get(key) {
                let path = module.as_str().ok_or(ManifestError::InvalidModule)?;
                if !relative(path) || !path.ends_with(".wasm") {
                    return Err(ManifestError::InvalidModule);
                }
            }
        }
        let client = wasm.get("ui").map(|_| Client::WasmV1);
        let server = wasm.get("server").map(|_| Server::WasmV1);
        if client.is_none() && server.is_none() {
            return Err(ManifestError::NoWasmRole);
        }
        return Ok(Roles { client, server });
    }
    let has = |names: &[&str]| names.iter().any(|name| files.contains(name));
    let server = has(&["index.server.ts", "index.server.tsx"]).then_some(Server::TypeScript);
    let export = &package["exports"]["./client"];
    let dsh = export.as_str().or_else(|| export["default"].as_str());
    let client = if has(&["index.hexu.tsx", "index.hexu.ts"]) {
        Some(Client::Hexu)
    } else if has(&["index.tpui.tsx", "index.tpui.ts"]) {
        Some(Client::LegacyTpui)
    } else if has(&[
        "index.client.tsx",
        "index.client.ts",
        "index.client.jsx",
        "index.client.js",
    ]) {
        Some(Client::Paseo)
    } else if package["dsh"]["client"].is_object()
        && dsh.is_some_and(|path| {
            let path = path.strip_prefix("./").unwrap_or(path);
            relative(path) && files.contains(&path)
        })
    {
        Some(Client::Dsh)
    } else if files.contains(&"index.server.ts")
        && manifest["managerActions"]
            .as_object()
            .is_some_and(|actions| {
                actions
                    .values()
                    .any(|a| a["rpc"] == true && a["hidden"] != true)
            })
    {
        Some(Client::ManagerBridge)
    } else {
        None
    };
    Ok(Roles { client, server })
}

fn relative(path: &str) -> bool {
    !path.contains([':', '\\'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn wasm_never_falls_through_to_script() {
        let files = ["index.hexu.ts", "index.server.ts"];
        let check = |w| discover(&json!({"wasm":w}), &Value::Null, &files);
        assert_eq!(
            check(json!({"abi":1,"server":"a.wasm"})).unwrap(),
            Roles {
                client: None,
                server: Some(Server::WasmV1)
            }
        );
        assert_eq!(
            check(json!({"abi":2,"ui":"a.wasm"})),
            Err(ManifestError::UnsupportedAbi)
        );
        assert_eq!(
            check(json!({"abi":1,"ui":"../a.wasm"})),
            Err(ManifestError::InvalidModule)
        );
        assert_eq!(check(json!({"abi":1})), Err(ManifestError::NoWasmRole));
    }
    #[test]
    fn legacy_and_headless_selection() {
        let m = json!({"managerActions":{"list":{"rpc":true}}});
        let client = |f: &[&str]| discover(&m, &Value::Null, f).unwrap().client;
        assert_eq!(client(&["index.server.ts"]), Some(Client::ManagerBridge));
        assert_eq!(
            client(&["index.tpui.ts", "index.client.js"]),
            Some(Client::LegacyTpui)
        );
        assert_eq!(
            client(&["index.hexu.ts", "index.tpui.ts"]),
            Some(Client::Hexu)
        );
        assert_eq!(client(&[]), None);
    }
}
