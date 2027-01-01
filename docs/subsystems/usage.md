# Usage, pricing and statistics plugins

[Event history](history.md) · [Repository review](../code-map.md) · [Token definitions](../../crates/hexu-usage-api/src/lib.rs) · [Calculators](../../plugins/usage/src/lib.rs)

## From observations to comparable totals

```mermaid
flowchart LR
  raw["Native logs, ACP, daemon and cloud usage"] --> a["Source observations with provenance"]
  a --> b["Reconcile attempt IDs and counter semantics"]
  b --> t["Normalized tokens"]
  t --> stats["Usage and cache ratios"]
  t --> price["Price per attempt"]
  catalog["Versioned rate tables, tier and account"] --> price
  price --> estimate["API equivalent estimate"]
  b --> reported["Provider-reported charges"]
  b --> op["Latency, errors and resource usage"]
  stats & estimate & reported & op --> views["Manager, budgets, dashboards and exports"]
  billed["Private metering and invoice receipts"] -. compare .-> views
```

A single paid attempt may appear in a native rollout, an ACP rendering, a
daemon event and a provider report. Select one authoritative observation per
metric and attempt. Record matches, conflicts and unmatched observations.
Keep actual retries as separate attempts. Record whether values are deltas,
cumulative counters, snapshots or corrections. Never sum repeated cumulative
samples. Attribute costs at event time, including the model, account, route,
worker, region and rate revision used then.

## Implemented calculators

- `usage.tokens` expects inclusive prompt totals, cache reads and separate
  short and long write buckets. For 10 cached tokens out of 10 followed by
  0 out of 90, the combined hit rate is 10%. Report the ratio of totals.
  Requests missing numerator or denominator count as missing. Zero prompt
  tokens give no ratio. A request-level cache hit percentage is another metric.
- `usage.pricing` prices each distinct bucket once. Subtract reads and both
  write buckets from total prompt tokens before charging ordinary input.
  Output includes reasoning where applicable. Validate that known components
  fit their totals. A missing rate for a nonzero bucket gives an unknown
  estimate. An explicit zero rate is valid. The selected quote supplies
  currency, revision and integer billionths of a currency unit per token.
  Keep the uncached comparison so a cache write premium can exceed savings.
- The existing desktop stores disjoint input buckets. Its readers adapt
  Claude cache durations, inclusive Codex inputs and OpenCode reasoning.
  See `hexu-ui/src/statistics/readers.rs:697,946,1250`. Convert exactly once.
  Preserve legacy fallback pricing as a named compatibility mode when
  comparing `statistics/prices.rs:171` and Manager `server/statistics.ts:363`.
- These independent services calculate supplied data. No live price fetch,
  aggregation database, billing reconciliation or budget enforcement runs
  here. Run `cargo test --locked -p hexu-usage-plugin`.

## Additional projections

| Plugin family | Measurements and controls |
| --- | --- |
| Source coverage | Import lag, oldest gap, rejected records, deduplication, known versus estimated counts, replay progress, stale sources |
| Model efficiency | Prompt, output, reasoning, cache read and write tokens, context utilization, compaction frequency, tokens and cost per resolved task |
| Price catalog | Versioned model aliases, vendor and reseller routes, effective dates, input tiers, cache duration, region, service speed, search fees, subscriptions and discounts. Preserve both original estimates and explicitly repriced scenarios |
| Performance | Queue delay, time to first token, tokens per second, tool latency, turn duration and percentile distributions. Merge histograms before computing percentiles |
| Reliability | Provider errors, timeouts, retries, duplicate effects, cancellations, disconnects, replay gaps and restore success |
| Infrastructure | Worker uptime, CPU time, peak memory, GPU time, storage, transfer, relay bytes, checkpoint size and cold start time |
| Automation and collaboration | Trigger lag, completed runs, paused time, pending approvals, handoffs, external sends, dead letters and human outcomes |
| Engineering and learning | Changes, tests, reviews, merged work, reversions, evidence reuse, corrections, stale facts, summary size and retrieval quality |

Every measurement needs a stable name, definition version, unit, aggregation
rule, source lineage, coverage and time window. Preserve extensible event
payloads so new plugins can rebuild projections later. Avoid raw prompt text
and high-cardinality identifiers in telemetry labels. Keep drill-down inside
authorized history. Compute UTC windows once and local calendar boundaries
explicitly. Expose filters for tenant, host, backend, harness, provider,
account, model, project, agent, session, bot, tool and worker. A stale or
unavailable total must remain distinguishable from a measured zero.

Budget enforcement belongs at the host that can admit or stop work, including
when all views are closed. Reserve estimated cost before concurrency admission
and reconcile actual usage after completion. Keep spending caps, subscription
quotas, API-equivalent savings, infrastructure cost and customer invoices
separate. Never infer a paid invoice from token estimates.
