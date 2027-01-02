//! Project one authoritative observation per request attempt.
//! Keep original fields in history. Missing counters remain unknown.
pub mod budget;

use hexu_plugin_api::host::Contract;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    /// Total prompt tokens including all cache reads and writes.
    pub prompt: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub cache_write_hour: Option<u64>,
    /// Total generated tokens, inclusive of reasoning when reported.
    pub output: Option<u64>,
    pub reasoning: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UsageError {
    Inconsistent,
    Overflow,
    InvalidQuote,
}

impl Tokens {
    /// Known disjoint prompt buckets cannot exceed the total.
    pub fn validate(&self) -> Result<(), UsageError> {
        let cached = [self.cache_read, self.cache_write, self.cache_write_hour]
            .into_iter()
            .flatten()
            .try_fold(0u64, |a, b| a.checked_add(b))
            .ok_or(UsageError::Overflow)?;
        if self.prompt.is_some_and(|total| cached > total)
            || self
                .output
                .zip(self.reasoning)
                .is_some_and(|(total, part)| part > total)
        {
            return Err(UsageError::Inconsistent);
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheTotals {
    pub prompt: u128,
    pub read: u128,
    pub included: usize,
    pub missing: usize,
}
impl CacheTotals {
    pub fn hit_rate(&self) -> Option<f64> {
        (self.prompt > 0).then(|| self.read as f64 / self.prompt as f64)
    }
}

/// Host-selected per-request quote. Rates are billionths of a currency
/// unit per token. None indicates an unknown rate, including for cache writes.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub revision: String,
    pub currency: String,
    pub input: u64,
    pub read: Option<u64>,
    pub write: Option<u64>,
    pub write_hour: Option<u64>,
    pub output: u64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub revision: String,
    pub currency: String,
    pub token_cost_nanos: u128,
    pub uncached_cost_nanos: u128,
}

pub trait Usage: Send + Sync {
    fn cache(&self, requests: &[Tokens]) -> Result<CacheTotals, UsageError>;
}
pub trait Pricing: Send + Sync {
    fn estimate(&self, request: &Tokens, quote: &Quote) -> Result<Option<Estimate>, UsageError>;
}
pub const USAGE: Contract<dyn Usage> = Contract::new("usage.tokens", 1);
pub const PRICING: Contract<dyn Pricing> = Contract::new("usage.pricing", 1);
