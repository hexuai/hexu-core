# Hexu architecture diagrams

Use these maps to move from the product to a specific runtime decision.
The diagrams describe the target architecture. The [workspace inventory](development.md)
tracks implemented modules. The existing apps still run independently.

## Level 1 · System overview

```mermaid
flowchart TB
  user["Desktop, terminal, web and mobile"] --> client["Shared client"]
  client --> gateway["Managed Hexu gateway"]
  client --> direct["Direct backend connection"]
  gateway --> backend["Selected backend"]
  direct --> backend
  backend --> agents["Agents, workspaces and terminals"]
  agents --> owned["Hexu workers"]
  agents --> hosted["Provider-managed environments"]
  gateway --> services["Scoped services and plugins"]
  services --> bots["Manager, Bots and Memory"]
  services --> adapters["UI and server plugin adapters"]
  services --> storage["Storage providers by data owner"]
```

A client can talk to a managed gateway or a supported daemon directly.
The service that owns execution determines whether a job survives restarts,
can move to another host or can only continue from conversation history.

## Level 2 · Components and ownership

| Question | Diagram |
| --- | --- |
| Which code belongs to each plugin? | [Twenty review tracks](code-map.md) and [migration order](code-map.md#migration-order) |
| How do we archive conversations from many sources? | [Harness and environment](subsystems/history.md#independent-adapters), [event ingest](subsystems/history.md#event-ingestion-and-preservation) and [learning](subsystems/history.md#long-term-retrieval-and-learning) |
| How do we count cache hits and costs? | [Usage projections](subsystems/usage.md#from-observations-to-comparable-totals) |
| What can we reuse from DSH? | [Bundle review](subsystems/deepseek.md#translate-the-useful-parts) |
| What would disabling a plugin affect? | [Inspector](subsystems/surfaces.md#read-only-plugin-inspector) and [shared actions](subsystems/surfaces.md#one-operation-across-surfaces) |
| Which processes run today and which should survive a restart? | [Current owners](subsystems/processes.md#what-runs-today) and [target host](subsystems/processes.md#target-host) |
| Which features share databases and files? | [Existing readers and writers](repository-review.md#shared-state-across-current-processes), [working storage graph](subsystems/storage.md#runnable-plugin-graph) and [future APIs](subsystems/storage.md#provider-selection-beyond-records) |
| How do Paseo, DSH and WASM coexist? | [UI and server adapters](subsystems/plugins.md#ui-and-server-adapters) |
| Where does a request go? | [Clients, gateway and backends](architecture.md#how-a-session-reaches-a-process) |
| Which parts can we migrate independently? | [Shared libraries](architecture.md#repository-boundaries) |
| How does a paired client connect? | [Local, SSH, Tailscale and relay routes](subsystems/connectivity.md#connection-paths) |
| Who owns the live process? | [Agent execution](architecture.md#native-backend-and-runners) and [provider-owned jobs](subsystems/execution.md#one-model-for-different-owners) |
| What persists across a move? | [Terminal ownership](subsystems/execution.md#terminal-and-desktop-continuity) and [checkpoint boundaries](subsystems/checkpoint.md#choose-a-boundary-at-launch) |
| Who controls the screen? | [Computer Use](subsystems/desktop.md#one-desktop-multiple-clients) and [media paths](subsystems/desktop.md#media-is-independent-of-session-routing) |
| How do plugins run? | [Adapters](subsystems/plugins.md) and [service dependencies](subsystems/plugins.md#dependency-aware-lifecycle) |
| Where do events and data go? | [Event distribution](architecture.md#events-and-native-services), [bot connections](subsystems/bots.md#connections-have-three-separate-jobs) and [memory](../plugins/memory/README.md) |

## Level 3 · Lifecycle and decision points

| Operation | Diagram |
| --- | --- |
| Recover interrupted ingestion | [Source cursor and archive](subsystems/history.md#partial-import-and-recovery) |
| Dispatch a guest action | [Server and DSH bridge](subsystems/plugins.md#server-dispatch-and-dsh-bridge) |
| Restart a backend | [Worker reattachment](subsystems/processes.md#recovery-after-a-backend-restart) |
| Migrate a database | [Single-owner cutover](subsystems/storage.md#cutover-for-one-owner) |
| Validate a profile, mount services and drain tasks | [Registry lifecycle](subsystems/plugins.md#registry-lifecycle) |
| Recover a running session | [Worker survival](architecture.md#process-survival) and [execution states](subsystems/execution.md#execution-states) |
| Move an agent to another environment | [Continuity choices](subsystems/execution.md#moving-between-agents-and-environments), [cutover](subsystems/execution.md#cutover-and-recovery) and [CRIU restore](subsystems/checkpoint.md#durable-suspend-and-exclusive-activation) |
| Connect via the proposed Hexu relay | [Relay handshake](subsystems/connectivity.md#proposed-hexu-relay) |
| Take control from an agent | [Desktop handoff](subsystems/desktop.md#input-ownership) |
| Authorize an external send | [Mail approval](subsystems/bots.md#example-flow-for-a-gmail-assistant) |

## Saved versions

Mermaid sources live beside their respective specifications. Git keeps the
original system diagrams at `a2a06cf` and the expanded bot, memory, checkpoint
and plugin views at `310d20d`. Revision `d1c5e6b` added the overview and the
registry lifecycle. The current maps cover shared data, storage providers,
process boundaries and guest dispatch at `5b86604`. Current diagrams add history,
usage and the harness review. Render any committed revision from the repository root
with Node.js and Mermaid CLI (`mmdc`) on PATH.

```sh
node scripts/export-diagrams.mjs
node scripts/export-diagrams.mjs a2a06cf 310d20d
```

Each local HTML file in `exports/` contains only that revision's diagrams,
their source text and the full commit ID. It works offline. Rebuilding the
current view leaves prior revisions intact. Private cloud diagrams stay in
their own repository.
