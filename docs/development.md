# Parallel development and migration

The root Cargo package keeps the existing dependency path. Its library lives
in `crates/hexu-core` and re-exports the public modules. Build and test from
the hexu-core checkout.

| Workspace path | Status |
| --- | --- |
| crates/hexu-core | Public facade with network, origin, projection and paseo features |
| crates/hexu-origin, plugins/origin | Required public origin contract and built-in gateway validation plugin |
| crates/hexu-update-api, plugins/update-policy | UI background update and rollback eligibility |
| crates/hexu-domain, hexu-backend-api, hexu-auth | Origin and scoped IDs, routing, grants |
| crates/hexu-events, hexu-network, hexu-config | Projections, WebSockets and shared settings |
| crates/hexu-turbopaseo | Existing JSON models, TP1 and TP3 client codecs and local headers kept together for parity |
| crates/hexu-history-api and plugins/history | [Source bindings, immutable event revisions and provenance](subsystems/history.md) |
| crates/hexu-usage-api and plugins/usage | [Weighted token cache and pricing services](subsystems/usage.md) |
| crates/hexu-memory-api, plugins/memory, memory-policy and memory-records | Scoped service, grant policy, record adapter and optional search contract |
| plugins/inspector | [Registry snapshots, grant labels, impact and UI slot contracts](subsystems/surfaces.md) |
| crates/hexu-storage-api and plugins/storage-sqlite | Engine-independent record contract and optional local SQLite provider |
| crates/hexu-bot-api | Bot identity, scoped memory, worker targets, tool bindings, delivery keys and channel contracts |
| crates/hexu-runner-api, hexu-plugin-api | Checkpoint eligibility, plugin metadata, scoped service plans, native catalog and guest role bindings |
| crates/hexu-protocol, hexu-client, hexu-bindings | Reserved boundaries pending extraction |
| adapters/paseo, ghostex, orca, openmausbot | Reserved backend adapter directories |

The sibling prototypes hexu-backend and hexu-runner use relative paths to
domain and runner API crates. Keep these repositories side by side for now.
They have separate lockfiles and no service entry points. The community
repository hexu-plugins contains the submission process. Existing application,
gateway, mobile, distribution and plugin trees keep their layout.

## Strangler migration

The first consumer is the server's `ListenerConfig`. The server pins the
gateway instance, which requires [gateway.public-origin v1](../crates/hexu-origin/src/lib.rs).
The host registers the [built-in provider](../plugins/origin/src/lib.rs) in
its trusted catalog. An absent or incompatible service fails startup. The
dependency prevents unloading the provider while the gateway is active.
The server reads `HEXU_GATEWAY_PUBLIC_URL` and keeps its existing errors,
bind address and logging. It pins the contract, plugin API and provider to
one Git revision. Reverting the server integration restores its old parser
without a data migration.

The desktop host requires `updates.background` v1 for automatic update
work. Its built-in [policy](../plugins/update-policy/src/policy.rs) keeps
benchmarks and scripted sessions isolated. The UI owns process flags, user
preferences, scheduling, downloads, health checks and rollback. If the
service cannot start, leave background update work disabled.

Use the [repository review](repository-review.md) to identify readers and the
[process map](subsystems/processes.md) to identify lifetime and ownership.

1. Select one operation, one consuming repo and one rollback owner. Record
   its current behavior, fixtures, expected failures and compatibility range.
2. Build the replacement here. Compare it to the incumbent in tests or
   read-only shadow mode. Never duplicate mutations, paid jobs, terminal input,
   process ownership, relay registration or checkpoint activation.
3. After explicit adoption, pin a revision and route one call through a
   reversible switch. Keep the old path available. Record parity and errors.
4. Roll back on regression. Reconcile pending writes before changing owner.
   Remove the old path and its drift check only after stable deployment.

## Checks

See [testing](testing.md) for deterministic simulation and the scoped
transport policy proof.

Run `cargo fmt --all --check`, `cargo test --workspace --all-features --locked`
and `cargo test -p hexu-core --no-default-features --locked`. Use the
[README checks](../README.md#verify-and-migrate) for sibling compatibility.
Run `cargo test --locked` in each Rust prototype. Plugin example tests require
the umbrella checkout and are documented in [plugin adapters](subsystems/plugins.md).
