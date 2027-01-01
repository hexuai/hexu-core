//! The host selects a trusted provider for public gateway origin validation.
use hexu_plugin_api::host::Contract;
use url::Url;

pub const PUBLIC_ORIGIN: Contract<dyn PublicOrigin> = Contract::new("gateway.public-origin", 1);

pub trait PublicOrigin: Send + Sync {
    /// Normalize an HTTPS origin or a loopback HTTP origin. Reject credentials,
    /// paths beyond the root, queries, fragments and unusable ports.
    fn parse(&self, value: &str) -> Option<Url>;
}
