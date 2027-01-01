# Process placement and ownership

[Architecture](../architecture.md) · [Review evidence](../repository-review.md) · [Storage](storage.md) · [Plugin roles](plugins.md#ui-and-server-adapters)

**Target deployment.** A plugin is a replaceable service. A process is a
failure, privilege or lifetime boundary. One process can host many trusted
plugins. A plugin with a worker can export a local proxy. A thread keeps
blocking work off a hot path but shares privileges and failure with its host.

## What runs today

```mermaid
flowchart LR
  C["Desktop, CLI or mobile"] --> G["hexu-server gateway"]
  G -->|supervises| S["Paseo supervisor"]
  G -->|forwards connections| D["Paseo daemon worker"]
  S --> D
  C -. direct or paired route .-> D
  D -->|local SQLite and WAL thread| DB[("paseo.db")]
  D -->|launch or reattach| T["Detached terminal worker"]
  T --> P["PTY and shell"]
  D -->|enabled plugin| X["Parquet writer or CUA helper"]
  U["Desktop cache worker thread"] -->|local read only| DB
```

The managed gateway forwards streams and re-reads the backend port for new
connections. Paseo owns the active protocol endpoint and daemon data. Its
terminal launcher explicitly detaches a worker. That evidence does not
establish restart survival for every provider process. Existing UI, CLI
and mobile clients can also use direct routes. See the
[roadmap](https://github.com/hexuai/hexu/blob/main/docs/roadmap.md).

## Target host

Arrows show calls or supervision. Each box marked as a process has its own
lifetime. The service group fits inside the gateway by default. All product
features are selected as plugins. The host retains the minimum machinery to
verify the approved graph, enforce grants, dispatch calls and drain resources.

```mermaid
flowchart TB
  C["Client processes: desktop, CLI, iOS, Android, web"] -->|authenticated session| G
  C -->|optional| SSH["OpenSSH child or existing Tailscale service"]
  SSH --> G
  C --> R["Remote relay service: Paseo or Hexu"]
  R ---|outbound connector| G
  subgraph G["hexu-server process"]
    H["Host, graph and grant enforcement"] --> A["Identity, admission and route plugins"]
    A --> E["Projections and event delivery"]
    H --> M["Manager, Bots, Memory and scheduling plugins"]
    M --> DB["Storage adapters and local SQLite workers"]
    H --> B["Guest and connector proxies"]
  end
  A --> N["hexu-backend process"]
  A --> P["Paseo family supervisor and worker"]
  A --> F["External backend or provider API"]
  N --> F
  B --> W["Isolated WASM or script workers"]
  B --> K["Scoped MCP and connector processes"]
  E --> Q["Recorder process and private spool"]
  DB -. configured driver .-> DS["External database service"]
  N --> S["Independent runner supervisor process"]
  S --> J["Agent host process per recoverable tree"]
  S --> T["Standalone terminal worker process"]
  J --> J2["Agent CLI, dedicated PTYs and children"]
  T --> T2["Shell and jobs"]
  S --> V["Optional VM or container runtime"]
  S --> D["Desktop capture and input helper"]
  S --> X["Short-lived checkpoint helper"]
  C -. authorized media .-> D
```

The current Paseo relay connector stays with the endpoint that owns pairing
until a compatible gateway takes over. A remote SSH forward changes the path
to a host. It does not transfer agent ownership.

## Placement decisions

| Component | Default placement and lifetime | When it stops or fails |
| --- | --- | --- |
| Domain types, guest contracts, protocol codecs, FFI and registry | Library inside each participating process. Keep a registry per authorized scope. No core daemon | Rebuild the graph locally. Never serialize Rust pointers or handles across hosts |
| Desktop, CLI, web and mobile | Each application owns its connection manager, view models, device storage and UI adapters. Use background tasks for network, parsing, SQLite, spellcheck, indexing and file transfers | Losing a view releases its subscriptions and control claims. An independent worker owns long-lived jobs |
| SSH, mesh and relays | SSH child per managed tunnel or shared leased connection. Use the system mesh service. Relays are separately deployed services. Direct LAN and local IPC need neither | Drop the route, retain stable origin, reauthenticate and resume by cursor |
| Gateway | One process per managed host profile. Trusted admission, authorization, protocol, routing, projection, settings, event, quota and service plugins in process | Preserve identity. Stop accepting privileged calls when a required policy fails. Reconnect clients after restart |
| Backend | Separate managed process per configured native or Paseo backend. Trusted API translators stay in the gateway. External daemons and managed provider jobs keep their own supervisors | Fault or switch one origin. Reconcile pending work and receipts before replay. Keep the upstream Paseo installation and its fork mutually exclusive on one home |
| Native conversations, workspaces, providers, permissions and sessions | In the native backend. Run Git, provider CLI and workspace commands as bounded children or durable runner jobs according to lifetime | Reopen authoritative state, reconnect to workers, verify remote handles. One owner for each schedule or run |
| Manager, Memory and Bots | Trusted service plugins inside the always-on gateway by default. One headless scheduler, queue owner and approval dispatcher per partition. No idle process per bot | Recover from durable inbox, outbox, cursors and approvals. Split into a tenant service with RPC and exclusive ownership if scaling independently |
| Database, search and storage | SQLite engine in each owning process, private store per instance, blocking work on a dedicated thread or bounded pool. External DB drivers in owner, database servers separate. Keep heavy embedding or model inference in a worker | Reopen under one writer. Rebuild disposable indexes. Keep migrations, retention and backups with the data owner |
| Plugin execution | Trusted Rust adapters in their host. Bounded desktop Wasmi UI guests may run on a worker thread. Use separate restricted workers for server Wasmi, untrusted script/native code, AOT compilation and sidecars | Supervise by trust scope. Kill on deadline, reject stale output, preserve committed effects and remove the failed guest's registrations |
| External integrations | Isolated MCP or channel worker per credential and grant boundary. Share only within the same trust scope. A webhook receiver can be an edge service | Verify ingress, persist before acknowledging, back off and deduplicate. No ambient daemon credentials |
| Recording, speech and media | Parquet writer process owns its spool. Separate resource-heavy speech or capture helpers. Keep the viewer in the UI and the input arbiter on the host | Backpressure and quotas isolate optional sinks. Losing control lease stops input. Reconnect media independently |
| Runner | One supervisor per execution host and isolation scope, independent of backend restart. Process, sandbox and resource adapters inside it. VM monitor and container runtime outside | Rediscover workers, validate identity and generation. Never kill a job based on PID alone |
| Agent, terminal and background job | Independent agent host per recoverable tree. Terminal worker owns PTY handles, resize, replay and input. PTY is an OS primitive. A dedicated terminal worker can live inside a checkpoint tree. Promote a detached job to an independent worker when needed | Restart the control plane without replacing the tree. A reboot needs durable restore or logical continuation |
| CRIU and VM checkpoints | Privilege-limited helper per operation, outside the captured tree. Checkpoint storage is a separate capability | Quiesce, fence, stage and restore stopped. Activate one generation. Reconcile uncertain ownership before resuming |
| Hosted service | Private control plane, external identity provider and isolated tenant hosts. Keep account, billing and provisioning processes outside customer session workers | A local-only installation has no cloud dependency. Provider outages never authorize duplicate paid jobs |

## Recovery after a backend restart

```mermaid
sequenceDiagram
    participant G as Gateway
    participant B as Backend
    participant S as Runner supervisor
    participant W as Independent worker
    participant J as Durable journal
    B->>S: Start once with execution ID and generation
    S->>W: Launch dedicated tree and retain handles
    W->>J: Publish owner and append sequenced output
    Note over G,B: Backend restarts or upgrades
    W->>J: Keep running and buffer bounded replay
    G->>B: Start replacement and check health
    B->>S: Reattach with last cursor and expected generation
    S->>W: Verify instance identity and owner
    alt Match
        W-->>B: Replay missing output then follow live
        G->>B: Resume authorized calls
    else Ambiguous or stale
        S-->>B: Block new input and reconcile
    end
```

Use private authenticated IPC, version negotiation, scoped caller identity,
bounded frames, cancellation, deadlines and sequence numbers across process
boundaries. Hold a lease on the local proxy while a remote resource still
depends on it. Drain or explicitly transfer ownership before unloading. An
in-process dependency edge alone cannot keep another process alive. Treat a
reboot separately using [checkpoint preflight](checkpoint.md) and a change of
agent separately using [logical continuity](execution.md).

## Deployment choices

- **Direct client** uses an existing daemon, its adapters and its workers.
  Do not start a local gateway, database service or runner just to view it.
- **Local managed** uses the gateway plus the selected backend. Start the
  runner for owned work. Enable only requested guests, stores and helpers.
- **Automation host** runs without a UI. Add the Bots, channel, policy,
  scheduling and durable queue plugins it needs. Use workers on demand.
- **Hosted or remote** keeps the same service interfaces. Cross process and
  host boundaries through scoped proxies. Provision and meter separately.
  An external provider may expose only status, cancel and resume APIs.

Only the synchronous native catalog and dependency graph are executable
here. Process supervisors, remote proxies, quotas and the deployment
profiles above describe migration targets.
