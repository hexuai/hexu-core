//! Eligibility for automatic update work, independent of release delivery.
use hexu_plugin_api::host::Contract;

pub const BACKGROUND_UPDATES: Contract<dyn BackgroundUpdates> =
    Contract::new("updates.background", 1);

pub trait BackgroundUpdates: Send + Sync {
    /// The host still owns user preferences, polling, installation and rollback.
    fn enabled(&self, startup_benchmark: bool, scripted: bool) -> bool;
}
