//! Isolated pure scalar budget comparison and observation-transition policy for [`crate::budget`].
//!
//! All functions in this module are pure scalar `pub const fn` roots verified
//! with Anneal (`gate8-budget-anneal.json`).

/// Canonical label code when no budget threshold is reached.
pub const LABEL_NONE: u8 = 0;
/// Canonical label code when only the token budget is reached.
pub const LABEL_TOKEN: u8 = 1;
/// Canonical label code when only the cost budget is reached.
pub const LABEL_COST: u8 = 2;
/// Canonical label code when both token and cost budgets are reached.
pub const LABEL_BOTH: u8 = 3;

/// Returns `true` iff a positive token limit is configured (`limit_tokens > 0`),
/// token usage is present (`has_usage`), and `used_tokens >= limit_tokens`.
#[inline]
pub const fn token_budget_reached(limit_tokens: u64, has_usage: bool, used_tokens: u64) -> bool {
    limit_tokens > 0 && has_usage && used_tokens >= limit_tokens
}

/// Returns `true` iff either token or cost threshold is reached.
#[inline]
pub const fn any_reached(tokens_reached: bool, usd_reached: bool) -> bool {
    tokens_reached || usd_reached
}

/// Returns `true` iff at least one threshold became reached compared to the previous state.
#[inline]
pub const fn newly_reached(
    prev_tokens: bool,
    prev_usd: bool,
    next_tokens: bool,
    next_usd: bool,
) -> bool {
    (next_tokens && !prev_tokens) || (next_usd && !prev_usd)
}

/// Maps reached threshold flags to their canonical static label code (`0..=3`).
#[inline]
pub const fn reached_label_code(tokens_reached: bool, usd_reached: bool) -> u8 {
    if tokens_reached {
        if usd_reached { LABEL_BOTH } else { LABEL_TOKEN }
    } else if usd_reached {
        LABEL_COST
    } else {
        LABEL_NONE
    }
}

/// Returns `true` iff no threshold is reached and host per-agent tracking should be cleared.
#[inline]
pub const fn observe_should_clear(next_tokens: bool, next_usd: bool) -> bool {
    !(next_tokens || next_usd)
}

/// Returns the notification label code (`0..=3`) for a budget observation step.
///
/// Emits `LABEL_NONE` (`0`) whenever no threshold is reached or no threshold became newly reached;
/// otherwise emits the canonical label code of `(next_tokens, next_usd)`.
#[inline]
pub const fn observe_notify_code(
    prev_tokens: bool,
    prev_usd: bool,
    next_tokens: bool,
    next_usd: bool,
) -> u8 {
    if (next_tokens && !prev_tokens) || (next_usd && !prev_usd) {
        if next_tokens {
            if next_usd { LABEL_BOTH } else { LABEL_TOKEN }
        } else if next_usd {
            LABEL_COST
        } else {
            LABEL_NONE
        }
    } else {
        LABEL_NONE
    }
}

/// Returns `true` iff this observation step should issue a one-shot cancellation request.
///
/// Requires at least one reached threshold, `stop_running`, `is_running`, and that cancellation
/// has not already been requested in the current running period (`!prev_cancel_requested`).
#[inline]
pub const fn observe_cancel(
    prev_cancel_requested: bool,
    next_tokens: bool,
    next_usd: bool,
    stop_running: bool,
    is_running: bool,
) -> bool {
    (next_tokens || next_usd) && stop_running && is_running && !prev_cancel_requested
}

/// Returns the next `cancel_requested` latch state after a budget observation step.
///
/// Latched `true` while any threshold is reached and `stop_running && is_running`; resets to
/// `false` whenever the agent stops running, `stop_running` is disabled, or thresholds clear.
#[inline]
pub const fn observe_cancel_requested(
    next_tokens: bool,
    next_usd: bool,
    stop_running: bool,
    is_running: bool,
) -> bool {
    (next_tokens || next_usd) && stop_running && is_running
}
