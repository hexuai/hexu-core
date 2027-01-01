# Testing Hexu Core

Run from the repository root. The [workspace tests](development.md#checks)
cover integration, protocols and storage. The checks below also run in CI.

## Deterministic simulation testing

```sh
cargo test --locked -p hexu-core --no-default-features --test dst
```

[The reconnect simulation](../tests/dst.rs) drives the real route table
through all 120 orders of two replacement connections, an invalid handshake,
a delayed reply and a delayed close. A separate model predicts which
connection should own the route after each step. A failure reports the tick
and full schedule. Rerun the command to replay the same schedules. The test
uses no clock, socket or random input. It covers routing decisions, leaving
actual transport and process behavior to integration tests.

## Background update policy

```sh
cargo test --locked -p hexu-update-policy-plugin --test dst
(cd ../hexu-ui && cargo test --locked --lib background_updates)
```

The [policy simulation](../plugins/update-policy/tests/dst.rs) covers 256
four-step schedules. It checks the current decision after each change,
restart or poll without contacting a release service. The UI tests exercise
the actual plugin binding and launch flags.

## Public gateway origins

```sh
cargo test --locked -p hexu-origin-plugin
(cd ../hexu-server && cargo test --locked -p hexu-server public_url)
```

The second command needs the server checkout. It exercises startup in a
temporary home on a dynamically assigned loopback port. The server should
reject remote HTTP before launching a backend and should log a normalized
HTTPS origin without changing the bind address.

## Verify the transport rule

Use the [pinned Anneal release](https://github.com/google/anneal/releases/tag/anneal-v0.2.0-alpha.19)
on Linux x86-64. The verifier and its Lean toolchain are development tools.

```sh
cargo install --locked cargo-anneal@0.2.0-alpha.19
cargo anneal setup </dev/null
mkdir -p target
cargo anneal verify --request plugins/origin/anneal.json --receipt-out target/origin-receipt.json
cargo anneal verify --request plugins/update-policy/anneal.json --receipt-out target/update-receipt.json
```

Require exit code zero and a verified selected unit for `permits_transport`.
The [request](../plugins/origin/anneal.json) compiles the production
[policy module](../plugins/origin/src/policy.rs) in isolation.
The [specification](../plugins/origin/proof/Spec.lean) requires termination
and the expected return value for all 16 Boolean inputs. Port zero is always
rejected. Otherwise HTTPS is accepted, and HTTP requires loopback.
The [proof](../plugins/origin/proof/Proof.lean) checks the captured Rust
function against those cases. Review the receipt's assumptions on each run.
Anneal is experimental. URL syntax, host classification, conversion to the
four flags and the rest of the server remain outside this proof.

For the second receipt require a verified `background_updates_enabled` unit.
The [update contract](../plugins/update-policy/proof/Spec.lean) allows
background work only on ordinary launches. The [proof](../plugins/update-policy/proof/Proof.lean)
covers termination and the Boolean result for all four input combinations.
It does not cover launch flag detection, the update process or rollback.
