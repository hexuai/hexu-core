//! Pure session token and cost budget comparison and observation state rules.
//!
//! Hosts retain per-agent state storage, UI presentation, and cancellation effects.

#[path = "budget_policy.rs"]
pub mod policy;

use serde::{Deserialize, Serialize};

/// Configured session usage budget thresholds.
///
/// A `tokens` value of `0` disables the token limit. A non-finite or
/// non-positive `usd` value disables the cost limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BudgetLimits {
    pub tokens: u64,
    pub usd: f64,
}

impl BudgetLimits {
    /// Returns `true` when at least one valid budget threshold is configured.
    #[inline]
    pub fn enabled(self) -> bool {
        self.tokens > 0 || self.usd_limit().is_some()
    }

    /// Returns the configured USD limit when finite and strictly positive.
    #[inline]
    pub fn usd_limit(self) -> Option<f64> {
        (self.usd.is_finite() && self.usd > 0.0).then_some(self.usd)
    }

    /// Compare resolved session usage against the configured budget limits.
    #[inline]
    pub fn compare(self, usage: SessionUsage) -> BudgetReached {
        let (has_tokens, used_tokens) = match usage.tokens {
            Some(n) => (true, n),
            None => (false, 0),
        };
        BudgetReached {
            tokens: policy::token_budget_reached(self.tokens, has_tokens, used_tokens),
            usd: self
                .usd_limit()
                .zip(usage.usd)
                .is_some_and(|(limit, usd)| usd.is_finite() && usd >= limit),
        }
    }
}

/// Which configured session budget thresholds have been reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BudgetReached {
    pub tokens: bool,
    pub usd: bool,
}

impl BudgetReached {
    /// Returns `true` when either token or cost budget has been reached.
    #[inline]
    pub const fn any(self) -> bool {
        policy::any_reached(self.tokens, self.usd)
    }

    /// Returns `true` when at least one threshold became reached compared to `previous`.
    #[inline]
    pub const fn newly_reached(self, previous: Self) -> bool {
        policy::newly_reached(previous.tokens, previous.usd, self.tokens, self.usd)
    }

    /// Static user-facing summary label for the reached thresholds.
    #[inline]
    pub const fn label(self) -> Option<&'static str> {
        label_from_code(policy::reached_label_code(self.tokens, self.usd))
    }
}

#[inline]
const fn label_from_code(code: u8) -> Option<&'static str> {
    match code {
        policy::LABEL_TOKEN => Some("Token budget reached"),
        policy::LABEL_COST => Some("Cost budget reached"),
        policy::LABEL_BOTH => Some("Token and cost budgets reached"),
        _ => None,
    }
}

/// Raw usage counters reported on an agent snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReportedUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_cost_usd: Option<f64>,
}

/// Resolved session-level usage totals suitable for budget comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionUsage {
    pub tokens: Option<u64>,
    pub usd: Option<f64>,
}

impl SessionUsage {
    /// Resolve conservative session totals from provider counters and session metrics.
    ///
    /// Precedence for tokens:
    /// 1. Cumulative `last_usage` counters for providers known to publish session totals.
    /// 2. Exact `"Total tokens"` session metric.
    /// 3. Conservative lower bound of formatted `"Tokens"` pair metric.
    ///
    /// Precedence for cost:
    /// 1. Cumulative `last_usage.total_cost_usd` for cumulative providers.
    /// 2. Conservative lower bound of formatted `"Cost"` metric.
    pub fn from_sources<'a, I>(
        provider: &str,
        last_usage: Option<ReportedUsage>,
        session_metrics: I,
    ) -> Self
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let mut totals = Self::default();
        if let Some(usage) = last_usage
            && provider_reports_cumulative_usage(provider)
        {
            totals.tokens = usage
                .input_tokens
                .zip(usage.output_tokens)
                .map(|(input, output)| input.saturating_add(output));
            totals.usd = usage
                .total_cost_usd
                .filter(|usd| usd.is_finite() && *usd >= 0.0)
                .map(|usd| if usd == 0.0 { 0.0 } else { usd });
        }

        let mut exact_tokens = None;
        let mut rounded_tokens = None;
        // Formatted session totals can round up. Compare their lower bound so
        // they never request a stop before a configured limit.
        for (label, value) in session_metrics {
            match label {
                "Total tokens" if totals.tokens.is_none() && exact_tokens.is_none() => {
                    exact_tokens = parse_exact_u64(value);
                }
                "Tokens"
                    if totals.tokens.is_none()
                        && exact_tokens.is_none()
                        && rounded_tokens.is_none() =>
                {
                    rounded_tokens = token_pair_floor(value);
                }
                "Cost" if totals.usd.is_none() => {
                    totals.usd = cost_floor(value);
                }
                _ => {}
            }
        }
        totals.tokens = totals.tokens.or(exact_tokens).or(rounded_tokens);
        totals
    }
}

/// Per-agent budget observation state tracked by a host across snapshots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BudgetAgentState {
    pub reached: BudgetReached,
    pub cancel_requested: bool,
}

/// Host-executed local effects requested by a budget observation step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BudgetAction {
    pub notify: Option<&'static str>,
    pub cancel: bool,
}

/// Result of advancing an agent's budget observation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BudgetTransition {
    pub state: BudgetAgentState,
    pub action: BudgetAction,
    /// `true` when no threshold is reached and the host should clear per-agent tracking.
    pub clear: bool,
}

/// Returns `true` for providers whose `last_usage` counters are cumulative session totals.
///
/// Other providers can report only the last turn or request in `last_usage`.
#[inline]
pub fn provider_reports_cumulative_usage(provider: &str) -> bool {
    matches!(provider, "pi" | "omp")
}

/// Advance per-agent notification and cancellation-request state for a budget comparison.
///
/// Notifies once per newly reached threshold and requests cancellation once per running period
/// when `stop_running` is enabled. Hosts remain responsible for storing state and performing
/// local effects such as toasts and cancellation commands.
#[inline]
pub const fn observe_budget(
    previous: BudgetAgentState,
    reached: BudgetReached,
    stop_running: bool,
    is_running: bool,
) -> BudgetTransition {
    let clear = policy::observe_should_clear(reached.tokens, reached.usd);
    let notify = label_from_code(policy::observe_notify_code(
        previous.reached.tokens,
        previous.reached.usd,
        reached.tokens,
        reached.usd,
    ));
    let cancel = policy::observe_cancel(
        previous.cancel_requested,
        reached.tokens,
        reached.usd,
        stop_running,
        is_running,
    );
    let cancel_requested =
        policy::observe_cancel_requested(reached.tokens, reached.usd, stop_running, is_running);

    BudgetTransition {
        state: BudgetAgentState {
            reached: if clear {
                BudgetReached {
                    tokens: false,
                    usd: false,
                }
            } else {
                reached
            },
            cancel_requested,
        },
        action: BudgetAction { notify, cancel },
        clear,
    }
}

/// Conservative lower bound for a formatted `"<in> ↑ · <out> ↓"` token pair.
pub fn token_pair_floor(value: &str) -> Option<u64> {
    let (input, output) = value.split_once(" ↑ · ")?;
    Some(token_floor(input)?.saturating_add(token_floor(output.strip_suffix(" ↓")?)?))
}

/// Conservative lower bound for a formatted token count (`"42"`, `"1.0K"`, `"1.0M"`).
pub fn token_floor(value: &str) -> Option<u64> {
    if let Some(exact) = parse_exact_u64(value) {
        return Some(exact);
    }
    let (number, step) = value
        .strip_suffix('K')
        .map(|n| (n, 100u64))
        .or_else(|| value.strip_suffix('M').map(|n| (n, 100_000)))?;
    let (whole, fraction) = number.split_once('.')?;
    if fraction.len() != 1 || !fraction.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    parse_exact_u64(whole)?
        .checked_mul(10)?
        .checked_add(u64::from(fraction.as_bytes()[0] - b'0'))?
        .checked_mul(step)?
        .checked_sub(step / 2)
}

/// Conservative lower bound for a formatted USD cost (`"$1.00"`, `"$0.123"`).
pub fn cost_floor(value: &str) -> Option<f64> {
    let value = value.strip_prefix('$')?;
    let (whole, fraction) = value.split_once('.')?;
    let half_step = match fraction.len() {
        2 => 0.005,
        3 => 0.0005,
        _ => return None,
    };
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let displayed = value.parse::<f64>().ok()?;
    displayed
        .is_finite()
        .then(|| (displayed - half_step).max(0.0))
}

#[inline]
fn parse_exact_u64(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_enabled_and_non_finite_handling() {
        for (tokens, usd, expected) in [
            (0, 0.0, false),
            (0, -1.0, false),
            (0, -0.0, false),
            (0, f64::NAN, false),
            (0, f64::INFINITY, false),
            (0, f64::NEG_INFINITY, false),
            (1, 0.0, true),
            (0, 0.01, true),
        ] {
            assert_eq!(BudgetLimits { tokens, usd }.enabled(), expected);
        }

        let limits = BudgetLimits {
            tokens: 100,
            usd: 1.0,
        };
        assert_eq!(
            limits.compare(SessionUsage {
                tokens: Some(99),
                usd: Some(f64::INFINITY),
            }),
            BudgetReached::default()
        );
        assert_eq!(
            limits.compare(SessionUsage {
                tokens: Some(100),
                usd: Some(f64::NAN),
            }),
            BudgetReached {
                tokens: true,
                usd: false,
            }
        );
    }

    #[test]
    fn cumulative_provider_usage_and_missing_cost() {
        let limits = BudgetLimits {
            tokens: 1000,
            usd: 0.5,
        };
        let reported = Some(ReportedUsage {
            input_tokens: Some(1000),
            output_tokens: Some(50),
            total_cost_usd: None,
        });

        let codex_usage = SessionUsage::from_sources("codex", reported, core::iter::empty());
        assert_eq!(limits.compare(codex_usage).label(), None);

        let pi_usage = SessionUsage::from_sources("pi", reported, core::iter::empty());
        assert_eq!(
            limits.compare(pi_usage).label(),
            Some("Token budget reached")
        );

        let sat = SessionUsage::from_sources(
            "omp",
            Some(ReportedUsage {
                input_tokens: Some(u64::MAX),
                output_tokens: Some(10),
                total_cost_usd: Some(-0.0),
            }),
            core::iter::empty(),
        );
        assert_eq!(sat.tokens, Some(u64::MAX));
        assert_eq!(sat.usd, Some(0.0));
        assert!(!sat.usd.unwrap().is_sign_negative());
    }

    #[test]
    fn rounded_metrics_use_conservative_lower_bounds() {
        let metrics = [("Tokens", "1.0K ↑ · 11 ↓"), ("Cost", "$1.00")];
        let usage = SessionUsage::from_sources("codex", None, metrics);
        assert_eq!(
            BudgetLimits {
                tokens: 1000,
                usd: 1.00,
            }
            .compare(usage)
            .label(),
            None
        );
        assert_eq!(
            BudgetLimits {
                tokens: 961,
                usd: 0.99,
            }
            .compare(usage)
            .label(),
            Some("Token and cost budgets reached")
        );
        assert_eq!(token_pair_floor("1.0M ↑ · 1.3K ↓"), Some(951_250));
        assert_eq!(token_pair_floor("1.23K ↑ · 1 ↓"), None);
        assert_eq!(token_floor("+10"), None);
        assert_eq!(token_floor("+1.0K"), None);
        assert_eq!(token_floor("0.0K"), None);
        assert_eq!(cost_floor("<$0.001"), None);
        assert_eq!(cost_floor("$+1.23"), None);
        assert_eq!(cost_floor("$0.00"), Some(0.0));
        assert_eq!(cost_floor("$0.001"), Some(0.0005));
    }

    #[test]
    fn exact_session_tokens_win_over_rounded_display_metrics() {
        let metrics = [("Tokens", "3.0K ↑ · 1 ↓"), ("Total tokens", "1000")];
        let usage = SessionUsage::from_sources("codex", None, metrics);
        let exact = BudgetLimits {
            tokens: 1000,
            usd: 0.0,
        };
        let above = BudgetLimits {
            tokens: 1001,
            usd: 0.0,
        };
        assert!(exact.compare(usage).tokens);
        assert!(!above.compare(usage).tokens);
    }

    #[test]
    fn observe_budget_notifies_once_and_cancels_once_per_running_period() {
        let reached = BudgetReached {
            tokens: true,
            usd: false,
        };
        let t1 = observe_budget(BudgetAgentState::default(), reached, false, true);
        assert!(!t1.clear);
        assert_eq!(
            t1.action,
            BudgetAction {
                notify: Some("Token budget reached"),
                cancel: false,
            }
        );

        let t2 = observe_budget(t1.state, reached, true, true);
        assert_eq!(
            t2.action,
            BudgetAction {
                notify: None,
                cancel: true,
            }
        );

        let t3 = observe_budget(t2.state, reached, true, true);
        assert_eq!(t3.action, BudgetAction::default());

        let t4 = observe_budget(t3.state, reached, true, false);
        assert_eq!(t4.action, BudgetAction::default());
        assert!(!t4.state.cancel_requested);

        let t5 = observe_budget(t4.state, reached, true, true);
        assert!(t5.action.cancel);
        assert_eq!(t5.action.notify, None);

        let both = BudgetReached {
            tokens: true,
            usd: true,
        };
        let t6 = observe_budget(t5.state, both, true, true);
        assert_eq!(t6.action.notify, Some("Token and cost budgets reached"));
        assert!(!t6.action.cancel);

        let cleared = observe_budget(t6.state, BudgetReached::default(), true, true);
        assert!(cleared.clear);
        assert_eq!(cleared.action, BudgetAction::default());
    }
}
