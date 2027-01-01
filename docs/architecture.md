# Hexu architecture

[Diagrams by detail level](diagrams.md) · [Implementation status](development.md)

**Target design for incremental migration.** Today hexu-core is a Rust library.
It contains routing contracts, capability checks, settings, optional projections,
WebSockets, a scoped plugin registry and a Paseo client codec. The [README](../README.md) describes what
builds today. The native backend, standalone Rust runner, Hexu relay and native
mobile bindings below are proposals. Existing applications keep working during
extraction.

- [Code map and migration review](code-map.md)
- [Event history, harnesses and learning](subsystems/history.md)
- [Usage, pricing and projections](subsystems/usage.md)
- [DeepSeek Harness built-in services](subsystems/deepseek.md)
- [Plugin inspector, UI slots and remaining features](subsystems/surfaces.md)
- [Shared data and packaging review](repository-review.md)
- [Process placement, restart and isolation](subsystems/processes.md)
- [Storage providers and data ownership](subsystems/storage.md)
- [Linux checkpoint and restore](subsystems/checkpoint.md)
- [Plugin SDK adapters and WASM guests](subsystems/plugins.md)
- [Always-on bots and service integrations](subsystems/bots.md)
- [Connection paths, relay ownership and SSH](subsystems/connectivity.md)
- [Normalized execution and session migration](subsystems/execution.md)
- [Agent Computer Use and the Desktop tab](subsystems/desktop.md)

## How a session reaches a process

Solid arrows show runtime relationships. Dotted arrows show shared code.
The client can use a managed gateway or a directly configured adapter.

```mermaid
flowchart TB
  desktop["hexu-ui and hexu-cli"] --> client["Headless client"]
  mobile["iOS and Android"] --> bindings["Swift and Kotlin bindings"] --> client
  web["Web and SDK clients"] --> client
  core["hexu-core libraries"] -.-> client
  core -.-> gateway
  core -.-> native
  core -.-> runner
  client --> routes["Local IPC, LAN, Tailscale, SSH or Hexu relay"]
  routes --> gateway["hexu-server"]
  client --> direct["Direct adapter"]
  direct --> external["External daemon"]
  client --> relay["Paseo pairing and relay"]
  relay --> paseo["Paseo or hexu-paseo"]
  gateway --> router["Admission and backend routing"]
  router --> native["hexu-backend"]
  router --> paseo
  router --> others["Ghostex, Orca.dev, OpenMausBot and custom adapters"]
  gateway --> supervisor["Managed process supervision"]
  supervisor --> native
  supervisor --> paseo
  native --> runner["hexu-runner"]
  native --> managed["Provider-managed execution"]
  native --> desktopService["Desktop sessions and Computer Use"]
  client -->|Authorized viewer| desktopService
  paseo --> workers["Existing Paseo workers"]
  router --> events["Authorized event streams"]
  events --> consumers["Clients, Manager, plugins and recording"]
```

See [connections and relay ownership](subsystems/connectivity.md) for direct
access, relay compatibility, SSH, Tailscale and the gateway transition.

## Repository boundaries

| Repository | Owns |
| --- | --- |
| hexu | Product roadmap, release coordination, packaging and bundled plugins |
| hexu-plugins | Community submissions, review and catalog. First-party implementations stay in hexu/plugins |
| hexu-core | Shared domain and operation types, client, networking, protocol adapters, event contracts, runner API and bindings |
| hexu-server | Public listeners, admission, managed backend lifecycle, routing, native services and optional recording |
| hexu-backend | Native Rust implementation registered as `hexu`, agent orchestration, conversations, permissions, provider integrations and durable application data |
| hexu-runner | Process ownership, PTYs, execution environments, resource controls, worker recovery and replay |
| hexu-paseo | Existing enhanced daemon, pairing, protocol extensions and surviving workers during migration |
| hexu-ui, hexu-cli | Desktop presentation and CLI commands, installation and host integrations |
| ios, android | Native presentation, notifications, secure credential storage and app lifecycle |
| hexu-cloud | Tenant provisioning, accounts and billing outside the session API |

The shared code lives in a Cargo workspace. Split additional crates when dependency isolation or
independent releases justify it. Keep the name `hexu-backend` for the native
implementation. A host can embed the library without starting another daemon.

```mermaid
flowchart LR
  applications["Clients and gateway"] --> api["Domain operations and typed results"]
  api --> services["Backend service interfaces"]
  services --> adapters["Native and external adapters"]
  adapters --> transport["Networking and protocol codecs"]
  api --> state["Projections, subscriptions and recovery"]
  api --> policy["Identity, capabilities and grants"]
  services --> extensions["Plugin and recording contracts"]
  native["Native backend"] --> execution["Runner API and lifecycle events"]
  workers["Execution workers"] --> execution
```

## Backends and shared operations

Keep two interfaces. The gateway's managed process interface handles spawn,
endpoint discovery, health, reload, shutdown and wait. The domain interface
exposes services for agents, conversation history, workspaces, terminals, files,
Git, permissions, providers, usage, automation, plugins and events. External
daemons do not require process supervision.

| Target | Adapter plan |
| --- | --- |
| `hexu` | Native implementation, usable directly or through the gateway |
| `paseo`, `hexu-paseo` | Share the Paseo adapter. Start with JSON and negotiate supported extensions per connection |
| `ghostex`, `orca` (Orca.dev), `openmausbot` | Independent adapters. Verify actual APIs and expose only supported operations |
| Custom | Register a stable backend identifier, versioned capabilities and adapter implementation |

Record the backend, stable host ID and native resource ID together. Keep
installation choice separate from storage identity. Upstream and enhanced
Paseo share the existing Paseo home when switching compatible installations.
Preserve the canonical origin for existing resources across a build switch.
Never use an address or a provider name as the host identity.

For every operation define inputs, typed results, required capability, effects,
cancellation and deduplication semantics. Distinguish native, adapted,
host-provided and unsupported operations. Missing capabilities are unsupported.
Every request gets a terminal result, including unavailable operations. Check
current grants at dispatch and while streaming. Keep extensions namespaced.

The headless client owns timeouts, heartbeats, request multiplexing, bounded
queues, backoff, subscriptions and reconciliation for each independent host.
Capture the connection token with pending work. Discard stale replies after
reconnect. Fail ambiguous mutations unless the server guarantees deduplication
by client ID and operation ID. Keep newer drafts intact.

## Native backend and runners

```mermaid
flowchart TB
  backend["hexu-backend"] --> sessions["Sessions and permissions"]
  sessions --> conversations["Conversations, attachments and event journal"]
  sessions --> workspaces["Workspaces, files, Git and worktrees"]
  sessions --> agents["Agent orchestration and schedules"]
  agents --> providers["Provider adapters"]
  providers --> examples["Codex, Claude Code, Gemini, OpenCode, Pi"]
  providers --> managed["Provider-managed cloud job or remote environment"]
  providers --> runner["hexu-runner API"]
  workspaces --> runner
  runner --> workloads["Agent host, terminal worker owning PTYs, commands, services and plugins"]
  workloads --> local["Local or sandboxed"]
  workloads --> isolated["Container or smolvm"]
  workloads --> remote["Remote host or cloud worker"]
  runner --> controls["CPU, memory, tasks, filesystem and network policies"]
  runner --> lifecycle["Freeze, resume, checkpoint and migration"]
```

Select the backend, provider, model and execution environment independently
where supported. An agent, terminal and dev server may share a workspace and
microVM. The backend owns logical sessions and provider decisions. For Hexu-managed
execution the runner
owns OS handles and process lifetime. For provider-managed execution the
adapter tracks a remote handle and the provider owns the process. A remote
connection to a host does not
by itself move a workload or grant permission to run one.

### Process survival

```mermaid
sequenceDiagram
  participant B as Backend
  participant W as Independent worker
  participant P as Agent or PTY
  participant J as Registry and journal
  B->>W: Start workload with stable ID
  W->>P: Spawn and retain handles
  W->>J: Record identity, endpoint and protocol version
  P-->>W: Output
  W->>J: Append output and sequence
  Note over B: Backend stops or upgrades
  P-->>W: Continue running
  W->>J: Buffer output and exit status
  B->>J: Rediscover workers after restart
  B->>W: Verify identity and negotiate ownership
  W-->>B: Snapshot and replay after acknowledged cursor
  B->>W: Resume live subscription
```

A PTY is a pseudo-terminal. A terminal worker is the long-lived
process owning one or more PTYs. Only the actively claimed view should change a PTY’s size.
Maintain separate agent and terminal paths. Preserve the behavior of
hexu-paseo's agent-process host, surviving commands, input FIFO, output file
stream and interrupted-output reconciliation. PTY workers own terminal handles,
input, resize, output replay and exit status. Keep terminal rendering in the
client. Background jobs retain independent cancellation and cleanup policies.

- A disconnect, UI exit, gateway restart or backend crash must leave eligible
  workloads running. Persistent workers must outlive the process being replaced.
  Embedding the runner alone cannot provide this guarantee.
- Reattach only after verifying process identity and ownership. Allow one input
  owner. Bound retained output and explicitly report replay gaps. Never reissue
  an agent prompt or terminal input as part of replay.
- Version worker IPC independently. Keep discovery, handshake, inventory and
  shutdown compatible. Drain older workers during upgrades. Reap abandoned
  processes only after establishing ownership and applying retention policy.
- Explicit termination follows workload policy. Reboot recovery requires a
  checkpoint or restartable workload. The existing Windows desktop stop closes
  terminals because a surviving worker can lock the installation directory.
- For smolvm migration, verify architecture, mounts and target readiness before
  pausing. Stage and validate the checkpoint, coordinate exclusive cutover and
  retire the source after confirmation. On failure, resume the source only when
  target ownership is ruled out.

## Events and native services

```mermaid
flowchart LR
  adapters["Backend adapters"] --> normalize["Normalize and attach origin"]
  workers["Runner and host events"] --> normalize
  normalize --> grants["Authorize and redact for each subscriber"]
  grants --> bus["Scoped event streams"]
  bus --> state["Snapshots and live clients"]
  bus --> plugins["Manager, plugins and automation"]
  bus --> record["Opt-in Parquet sink"]
  bus --> history["Authorized history archive"]
  history --> derived["Usage, evidence and compacted context"]
  bus --> other["Search, notifications, usage and diagnostics"]
```

Preserve stable event ID, backend, host ID, timestamp, type and payload.
Include workspace, session, agent and source sequence when available.
Preserve unfamiliar event types under `backend.extension` subject to recording
policy. Keep raw provider data out of general streams. Isolate slow consumers.
Use one projection per origin and access scope. Subscribe atomically to a
snapshot and subsequent changes. Refresh on lag, revision mismatch or reconnect.

Keep a single writer for shared Manager state, grants and schedules. Separate
Manager's home from its target host. Keep native plugin and WASM permissions
scoped. Recording stays opt-in. Computer Use negotiates media separately from
session control and retains a daemon stream fallback.

## Migration checkpoints

1. Keep existing consumers authoritative. Verify source drift and cross-language
   fixtures using the [README checks](../README.md#verify-and-migrate).
2. Introduce typed operations through one read-only adapter call. Test equal IDs
   across different origins, unsupported operations and late replies.
3. Adopt client networking one route at a time. Pass the
   [connection checks](subsystems/connectivity.md#compatibility-checks).
4. Prove agent, PTY and background job survival during crash, upgrade and
   reconnect. Check pending approvals, replay gaps and explicit termination.
5. Add native services and independent backend adapters incrementally. Require
   schema preflight, active-work confirmation, journaled handoff and health
   checks before a managed switch. Roll back on failure when ownership is clear.
6. Adopt mobile bindings and opt-in recording after parity tests. Remove each
   duplicate and its drift check only after ownership transfers.
