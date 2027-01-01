//! Independent statistics and pricing services for already reconciled history.
use hexu_plugin_api::host::{Context, Exports, Plugin};
use hexu_usage_api::*;
use std::{io, sync::Arc};

pub struct TokenUsage;
pub struct TokenPricing;

impl Plugin for TokenUsage {
    fn id(&self) -> &'static str {
        "usage"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(USAGE, Arc::new(TokenUsage))?;
        Ok(exports)
    }
}

impl Plugin for TokenPricing {
    fn id(&self) -> &'static str {
        "token-pricing"
    }
    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(PRICING, Arc::new(TokenPricing))?;
        Ok(exports)
    }
}

impl Usage for TokenUsage {
    fn cache(&self, requests: &[Tokens]) -> Result<CacheTotals, UsageError> {
        let mut totals = CacheTotals::default();
        for r in requests {
            r.validate()?;
            if let (Some(prompt), Some(read)) = (r.prompt, r.cache_read) {
                totals.included += 1;
                totals.prompt += u128::from(prompt);
                totals.read += u128::from(read);
            } else {
                totals.missing += 1;
            }
        }
        Ok(totals)
    }
}

impl Pricing for TokenPricing {
    fn estimate(&self, r: &Tokens, q: &Quote) -> Result<Option<Estimate>, UsageError> {
        r.validate()?;
        if q.currency.trim().is_empty() || q.revision.trim().is_empty() {
            return Err(UsageError::InvalidQuote);
        }
        let (Some(prompt), Some(read), Some(write), Some(hour), Some(output)) = (
            r.prompt,
            r.cache_read,
            r.cache_write,
            r.cache_write_hour,
            r.output,
        ) else {
            return Ok(None);
        };
        let fresh = prompt - read - write - hour;
        let cost = |count: u64, rate: u64| u128::from(count) * u128::from(rate);
        let generated = cost(output, q.output);
        let mut total = generated;
        for (count, rate) in [
            (fresh, Some(q.input)),
            (read, q.read),
            (write, q.write),
            (hour, q.write_hour),
        ] {
            if count == 0 {
                continue;
            }
            let Some(rate) = rate else { return Ok(None) };
            total = total
                .checked_add(cost(count, rate))
                .ok_or(UsageError::Overflow)?;
        }
        Ok(Some(Estimate {
            revision: q.revision.clone(),
            currency: q.currency.clone(),
            token_cost_nanos: total,
            uncached_cost_nanos: generated
                .checked_add(cost(prompt, q.input))
                .ok_or(UsageError::Overflow)?,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn usage(prompt: u64, read: u64) -> Tokens {
        Tokens {
            prompt: Some(prompt),
            cache_read: Some(read),
            cache_write: Some(0),
            cache_write_hour: Some(0),
            output: Some(10),
            reasoning: Some(6),
        }
    }
    fn quote() -> Quote {
        Quote {
            revision: "fixture".into(),
            currency: "USD".into(),
            input: 10,
            read: Some(1),
            write: Some(12),
            write_hour: Some(20),
            output: 50,
        }
    }
    #[test]
    fn weighted_ratio_excludes_unknowns() {
        let t = TokenUsage
            .cache(&[usage(10, 10), usage(90, 0), Tokens::default()])
            .unwrap();
        assert_eq!(t.hit_rate(), Some(0.1));
        assert_eq!((t.included, t.missing), (2, 1));
        assert_eq!(TokenUsage.cache(&[usage(0, 0)]).unwrap().hit_rate(), None);
        assert!(TokenUsage.cache(&[usage(3, 4)]).is_err());
    }
    #[test]
    fn charge_each_bucket_once() {
        let mut r = usage(100, 50);
        r.cache_write = Some(10);
        r.cache_write_hour = Some(5);
        let result = TokenPricing.estimate(&r, &quote()).unwrap().unwrap();
        assert_eq!(result.token_cost_nanos, 350 + 50 + 120 + 100 + 500);
        assert_eq!(result.uncached_cost_nanos, 1500);
        assert_eq!(
            TokenPricing
                .estimate(
                    &r,
                    &Quote {
                        read: None,
                        ..quote()
                    }
                )
                .unwrap(),
            None
        );
        assert_eq!(
            TokenPricing.estimate(&Tokens::default(), &quote()).unwrap(),
            None
        );
        r.reasoning = Some(11);
        assert_eq!(
            TokenPricing.estimate(&r, &quote()),
            Err(UsageError::Inconsistent)
        );
    }
    #[test]
    fn extreme_costs_do_not_wrap() {
        let r = Tokens {
            output: Some(u64::MAX),
            ..usage(u64::MAX, 0)
        };
        let q = Quote {
            input: u64::MAX,
            output: u64::MAX,
            ..quote()
        };
        assert_eq!(TokenPricing.estimate(&r, &q), Err(UsageError::Overflow));
    }
}
