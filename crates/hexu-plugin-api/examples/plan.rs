//! Inspect a deployment without loading any plugin code.
use hexu_plugin_api::registry::Deployment;
use std::process::ExitCode;

fn inspect() -> Result<(), String> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected a deployment JSON path")?;
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let deployment: Deployment = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let plan = deployment.resolve().map_err(|e| format!("{e:?}"))?;
    let ids = plan.startup_order().to_vec();
    let mut registry = plan
        .start(|instance, _| Ok::<_, std::convert::Infallible>(instance.id.clone()))
        .unwrap();
    for (index, id) in ids.iter().enumerate() {
        println!("{}. {id}", index + 1);
        for blocker in registry.blockers(id) {
            println!("   {blocker:?}");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match inspect() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("Cannot plan deployment: {reason}");
            ExitCode::FAILURE
        }
    }
}
