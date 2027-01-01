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

## Public gateway origins

```sh
cargo test --locked -p hexu-origin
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
cargo anneal verify --request crates/hexu-origin/anneal.json --receipt-out target/origin-receipt.json
```

Require exit code zero and a verified selected unit for `permits_transport`.
The [request](../crates/hexu-origin/anneal.json) compiles the production
[policy module](../crates/hexu-origin/src/policy.rs) in isolation.
The [specification](../crates/hexu-origin/proof/Spec.lean) requires termination
and the expected return value for all 16 Boolean inputs. Port zero is always
rejected. Otherwise HTTPS is accepted, and HTTP requires loopback.
The [proof](../crates/hexu-origin/proof/Proof.lean) checks the captured Rust
function against those cases. Review the receipt's assumptions on each run.
Anneal is experimental. URL syntax, host classification, conversion to the
four flags and the rest of the server remain outside this proof.
