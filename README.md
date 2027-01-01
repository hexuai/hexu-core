# hexu-core

Shared Rust code and portable contract examples for hexu-server, hexu-ui,
hexu-cli and future native iOS and Android clients. Each current implementation
remains authoritative until its consumer migrates. Nothing depends on core yet.

## Build and test

Run `cargo build --locked` and `cargo test --locked` in this checkout alone.

- `Frame` decodes JSON session envelopes. Route handshake and binary frames
  separately. Message fields are open-ended so clients can read new event types.
- `workspace_subscription` follows `hexu-ui/src/protocol.rs`'s
  `build_fetch_workspaces`. Compare parsed JSON against
  [the request fixture](fixtures/workspaces.json) in Rust, Swift or Kotlin.
  The example ID is arbitrary. Request correlation follows `hexu-cli/src/ws.rs`.
- `SETTINGS` exposes [CLI settings](shared/settings.json) in source order.
  Defaults are strings. Clients should decide which settings to expose locally.

## Keeping copies in sync

With sibling checkouts, run `./scripts/check-sync.sh`. It reports differences
and exits nonzero on drift or missing files. It never writes to a checkout.
It compares the CLI settings catalog, CLI and UI Standard Paseo notices,
and server and UI TurboPaseo fixture scripts. Add `--include-ui-settings`
to compare the UI test snapshot too. At import it lacked `directory-shadows`.

Review differences before copying updates into this repo. For protocol changes,
check the two Rust sources above manually and update the fixture and tests together.
To verify server-to-client binary examples with Bun and a sibling hexu-paseo checkout, run

```sh
out=$(mktemp -d)
bun scripts/tp-wire-fixture.ts write "$out"
cmp "$out/tp1.bin" ../hexu-ui/testdata/tp1.bin
cmp "$out/tp3.bin" ../hexu-ui/testdata/tp3.bin
```

## Migrating one contract at a time

Start with a parity test in the adopting client. Pin a core revision, switch
one call site, then remove the duplicate and its sync check once core owns it.
Keep reconnect policy, credentials and presentation in the apps. Native clients
can use the JSON examples before choosing a Rust bridge.

## Networking

The default `network` feature provides Tokio WebSockets. Use
`network::connect` for a client or wrap an upgraded server stream in
`network::Socket`. Secure connections use rustls with WebPKI roots.
The application sets timeouts, handles reconnects and supplies credentials.
Use `wss://` for remote connections. The network test binds a loopback port.

Build the initial JSON with `hello`, add app-specific fields, send it with
`Socket::send_json` and process the daemon handshake before subscribing.
Only advertise capabilities the caller implements. Match incoming
`network::Message` values before decoding session text. Binary messages
remain available for negotiated codecs.

With `default-features = false`, consumers can use their own transport.
The session types, settings and five-byte local TP3 header codec remain
available. The header layout and 32 MiB limit follow
`hexu-ui/src/daemon_socket.rs`. Payload compression and delta sync still
live in the existing implementations.
