# hexu-core

Shared Rust contracts for hexu-server, hexu-cli, hexu-ui and future iOS and
Android clients. This is a staging repository. Each existing implementation
remains authoritative until its consumer migrates. Licensed under
[GPL-2.0-only](LICENSE).

## Architecture and diagrams

[Browse by detail level and revision](docs/diagrams.md)

- [Code map and 20 migration reviews](docs/code-map.md)
- [History, harnesses and learning](docs/subsystems/history.md) · [Usage and pricing](docs/subsystems/usage.md)
- [DeepSeek Harness built-ins and design lessons](docs/subsystems/deepseek.md)
- [Plugin inspector, UI slots and remaining features](docs/subsystems/surfaces.md)
- [Review of shared dependencies across repositories](docs/repository-review.md)
- [Current and planned process boundaries](docs/subsystems/processes.md)
- [Storage plugins and runnable SQLite deployment](docs/subsystems/storage.md)
- [Workspace layout and migration gates](docs/development.md)
- [CRIU checkpoint and restore](docs/subsystems/checkpoint.md)
- [Plugin adapters and WASM](docs/subsystems/plugins.md)
- [Always-on bots and service integrations](docs/subsystems/bots.md)
- [Pluggable memory](plugins/memory/README.md) and [bot profiles](plugins/bots/README.md)
- [System map, ownership, workers and events](docs/architecture.md)
- [Paseo relay, Hexu relay, local access, SSH and Tailscale](docs/subsystems/connectivity.md)
- [Execution environments and session migration](docs/subsystems/execution.md)
- [Agent Computer Use, remote desktop and user takeover](docs/subsystems/desktop.md)

## Choosing features

| Feature | Contents |
| --- | --- |
| Always available | Backend routing, scoped IDs, event envelope, capability policy, CLI settings, runner preflight, plugin discovery, dependency resolution, memory and storage contracts |
| `projection` (default) | Snapshot and event replay from hexu-server using Tokio sync |
| `network` (default) | Async WebSocket client and upgraded server sockets, rustls and WebPKI roots |
| `origin` | The [public origin contract](crates/hexu-origin/src/lib.rs). Hosts register the [built-in validator](plugins/origin/src/lib.rs) separately |
| `paseo` | Paseo JSON models and request builders, TP1/TP3 client codecs, local stream headers |

A gateway can use `default-features = false, features = ["projection"]` to
avoid pulling in client sockets or Paseo. A native client with its own socket
can enable only `paseo`. No Swift or Kotlin bridge has been selected.

## Routing across backends

The [gateway roadmap](https://github.com/hexuai/hexu/blob/main/docs/roadmap.md)
and [adapter research](https://github.com/hexuai/hexu/blob/main/docs/research/daemon-adapters.md)
describe the target architecture. The adapter handshake is an internal model.
Existing Paseo clients keep their wire handshake and pairing identity.

1. Authenticate the connection and verify the stable host ID in the host application.
   Register an adapter handle in one `backend::Routes` per caller or tenant.
   Use a stable backend key across upgrades. Never derive identity from a socket address.
2. Key resources, requests and subscriptions with `Scoped`, which combines
   backend, host ID and the native ID. Resolve the capability from the operation
   in trusted code. Call `route` with the current scope on every dispatch.
   Missing and unrecognized capabilities are unsupported.
3. Keep the returned connection token with pending work. Call `accepts` with
   the reply or event origin before applying it. After reconnecting, discard old
   replies and subscriptions. Never replay mutations without deduplication guarantees.
4. Authorize and redact events before fan-out. Use one `projection::Projection`
   per origin and access scope. Subscribe for an atomic snapshot and live receiver.
   Resubscribe on lag, revision mismatch or reconnect. Projection revisions are
   local to that instance and independent from source event sequence numbers.

The gateway owns process supervision, admission, private transports and managed
backend switching. Adapters translate operations and normalize events. The
library does not launch daemons, persist credentials, record payloads or perform
a service handoff. See [routing tests](tests/backend.rs) for concurrent examples.

## Connecting a Paseo client

Use `network::connect` or wrap an upgraded stream in `network::Socket`.
Use authenticated secure connections for remote hosts. The application owns
timeouts, credentials, relay protection and reconnection.

Send `paseo::hello` with explicitly supported capabilities. The larger
`paseo::protocol::build_ui_hello` assumes the full UI feature set.
After negotiation, decode session JSON as `paseo::Frame` or use one
`paseo::turbopaseo::TurbopaseoClientSession` per connection. The
`tp3` module handles local five-byte stream headers separately.
Compare parsed subscription JSON with [the portable fixture](fixtures/workspaces.json).

## Verify and migrate

[Reproduce the reconnect simulation and verify the origin policy with Anneal](docs/testing.md)

Run these checks inside this checkout. The network test binds a loopback port.

```sh
cargo test --locked --no-default-features
cargo test --locked
cargo test --locked --workspace --all-features
```

With sibling repositories, run `./scripts/check-sync.sh` for read-only drift
checks. Unmodified snapshots are compared directly. For adapted files,
`scripts/upstream.sha256` tracks the original sources. Review changes before
refreshing hashes. Local edits expose the server scope parser, parameterize UI
identity and compression support, reuse the workspace builder and adapt codec tests.
Add `--include-ui-settings` to compare the UI fixture against the CLI catalog.
At import the UI fixture lacked `directory-shadows`.

Run `./scripts/check-wire.sh` with Bun and a sibling hexu-paseo checkout to
compare daemon fixtures and decode Rust client messages in TypeScript.

For each migration, add a parity test in the adopting repository, pin a core
revision, switch one call site and retire its duplicate and sync check when
core takes ownership.
