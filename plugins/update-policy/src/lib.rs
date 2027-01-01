//! Keep update and rollback work out of benchmark and scripted sessions.
mod policy;

use hexu_plugin_api::host::{Context, Exports, Plugin};
use hexu_update_api::{BACKGROUND_UPDATES, BackgroundUpdates};
use std::{io, sync::Arc};

pub struct UpdatePolicy;

impl Plugin for UpdatePolicy {
    fn id(&self) -> &'static str {
        "update-policy"
    }

    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(BACKGROUND_UPDATES, Arc::new(UpdatePolicy))?;
        Ok(exports)
    }
}

impl BackgroundUpdates for UpdatePolicy {
    fn enabled(&self, startup_benchmark: bool, scripted: bool) -> bool {
        policy::background_updates_enabled(startup_benchmark, scripted)
    }
}
