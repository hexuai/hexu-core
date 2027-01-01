# Hexu Core

## Plugins and adoption

- Expose shared behavior as versioned plugin services. Keep the API in
  `crates/`, implementations in `plugins/`, and deployment policy in the host.
- Declare hard dependencies in the host profile. Check missing providers,
  version mismatches and unload protection. Avoid direct implementation calls
  or silent fallbacks that bypass the selected service.
- Pin the same tested Git revision for related crates in a consumer. Test with
  its locked dependencies and keep its existing behavior covered.

## Anneal and deterministic simulation testing

- For new or changed deterministic policy decisions, check the production
  Rust function with [Google Anneal](https://github.com/google/anneal). Keep
  the request, Lean specification and proof beside the plugin. Derive the
  contract from documented behavior, caller expectations and parity tests.
- Follow [the verification guide](docs/testing.md). Run kernel replay, check
  the selected roots and assumptions, and require exit code zero without
  admitted proofs or relaxed verification flags. State what the proof covers.
  Keep receipts in `target/`. Add new requests to CI.
- Exercise plugin state transitions and failure orderings with deterministic
  simulation testing (DST). Use the real implementation with an independent
  model, explicit schedules or reproducible seeds, and no live services.
- Run `cargo fmt --all --check` and
  `cargo test --locked --workspace --all-features`. Include integration tests
  for host behavior outside the formal model.
