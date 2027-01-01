# Execution environments and session migration

[System architecture](../architecture.md) · [Desktop continuity](desktop.md)

**Design target.** A user can select any session, agent and destination in
one migration workflow. The planner must explain the best achievable continuity
before changing anything. Binding and ownership types are staged in [the harness API](../../crates/hexu-backend-api/src/harness.rs). A live migration service remains unavailable
in the current crate.

## One model for different owners

```mermaid
flowchart TB
  clients["Desktop, CLI, mobile and automation"] --> service["Session operations"]
  service --> logical["Stable Hexu session and ordered history"]
  logical --> binding["Current agent and execution binding"]
  binding --> adapter["Execution adapter"]
  adapter --> local["Hexu runner"]
  adapter --> provider["Provider API or SDK"]
  adapter --> external["External daemon"]
  local --> env["Local, sandbox, container, VM, remote or cloud worker"]
  provider --> job["Provider-owned cloud job, remote workspace or hosted agent"]
  external --> opaque["Backend-owned session"]
  env --> events["Normalized observations"]
  job --> events
  opaque --> events
  events --> logical
```

A cloud VM controlled by a Hexu worker and a hosted agent job can both run
remotely. Only the first necessarily has a Hexu process handle. A local CLI
may itself submit a cloud job. Record both bindings with a parent relationship
so closing the CLI does not falsely mark the remote job finished.

| Concept | Normalized contract |
| --- | --- |
| Logical session | Stable Hexu ID, lineage, participants, ordered turns, workspace reference and active binding revision |
| Agent | Backend and host origin, provider, model, native agent ID, provider session reference and supported input types |
| Execution | Stable execution ID, owner, placement, native handle, parent execution if any, generation and last observed state |
| Environment | Owner, host or provider account reference, platform, architecture, workspace and mount mappings, available tools and resource limits |
| Capabilities | Independent support for create, observe, attach, input, interrupt, cancel, pause, checkpoint, export, import, resume, terminal, files and desktop control |
| Observation | Execution ID, origin, event ID, optional source sequence, timestamp, normalized state, reason and optional namespaced extension |
| Result | Accepted, completed, unsupported, denied, failed or outcome unknown, with operation ID and retry semantics |

Keep provider job references opaque. Resolve credentials in the destination's
authorized context. Do not store bearer credentials in handles or portable
bundles. Preserve native status alongside normalized state where policy allows.

## Execution states

```mermaid
stateDiagram-v2
  [*] --> Queued
  Queued --> Running
  Queued --> Cancelled
  Running --> Waiting: input or approval needed
  Waiting --> Running: resolved
  Running --> Paused: pause acknowledged
  Paused --> Running: resume acknowledged
  Running --> Completed
  Running --> Failed
  Running --> Cancelled: cancellation confirmed
  Waiting --> Cancelled
  Paused --> Cancelled
  Queued --> Failed
  Waiting --> Failed
  Paused --> Failed
```

Track observation separately as connected, disconnected or reconciling.
Losing a stream does not imply a stopped job. Poll or resume the provider
stream using its own cursor. When the final outcome is unknown, reconcile
before retrying a mutation. Show unsupported controls explicitly. Never infer
a PTY, filesystem, network route or checkpoint from a provider name.

## Moving between agents and environments

See [CRIU suspend and restore](checkpoint.md) for exact Linux process continuity across reboots and hosts.

Treat a change of agent, provider, backend, host or environment as independent
choices. Resolve moves using source export and target import capabilities.
One shared bundle avoids a separate converter for every possible pair.

```mermaid
flowchart TD
  choice["Select target agent and environment"] --> preflight["Check both endpoints, policy and current work"]
  preflight --> same{"Same running execution remains available?"}
  same -->|Yes, only access changes| attach["Reattach to existing execution"]
  same -->|Move required| checkpoint{"Compatible process or VM checkpoint?"}
  checkpoint -->|Yes| live["Transfer checkpoint and restore"]
  checkpoint -->|No| resume{"Target accepts native session state?"}
  resume -->|Yes| native["Native session resume"]
  resume -->|No| portable{"Permitted context export and target input?"}
  portable -->|Yes| handoff["Create successor agent with portable context"]
  portable -->|No| blocked["Block with reasons and preserve source"]
  attach --> preview["Preview retained, rebuilt and unavailable state"]
  live --> preview
  native --> preview
  handoff --> preview
```

Reattachment is a route change. It does not move compute. A request to leave
a host cannot be satisfied by silently reconnecting to that host. Native
resume may start a fresh process. Portable continuation preserves the Hexu
conversation and lineage while recording the new agent identity. Label the
handoff in history. Never promise hidden model state or identical behavior.

| Example | Plan to offer when supported |
| --- | --- |
| Local agent to remote container | Materialize workspace and resume the native session or start a successor |
| Remote microVM to compatible microVM | Restore a verified checkpoint with mapped mounts and exclusive cutover |
| Provider cloud to another provider | Export allowed context and artifacts, create a new target job and map its ID |
| Provider cloud to local agent | Import available changes and context, verify tools, then continue locally |
| Local to provider cloud | Preview uploaded files, transcript and policy restrictions before submission |
| Agent change on the same host | Preserve logical history and workspace, create a fresh agent binding |
| Provider with no export or target input | Explain the missing capability. Leave the original session available |

### Portable session bundle

- Versioned manifest with source origin, logical session ID, prior binding,
  history watermark, artifact digests and transfer ID.
- Authorized transcript, summaries, decisions, open tasks, relevant tool results,
  attachments and references to retained history. Fit the target context budget
  and report omissions. Treat imported text as historical data.
- Workspace revision, tracked changes, selected untracked files, artifact
  references, working directory and explicit path remapping. Preview conflicts,
  missing dependencies, data leaving the host and destination costs.
- Inventory pending input, outstanding side effects, terminals, jobs and
  desktops. Reauthorize sensitive actions. Never replay tool calls, keystrokes,
  permission decisions or an in-flight prompt automatically.
- Exclude credentials, device grants, control leases and provider-private
  state. Recreate tools and credentials under destination policy.

### Cutover and recovery

```mermaid
sequenceDiagram
  participant C as Client
  participant M as Migration coordinator
  participant S as Source adapter
  participant T as Target adapter
  C->>M: Plan against current binding revision
  M->>S: Inspect export and quiescence capabilities
  M->>T: Check capacity, compatibility and grants
  M-->>C: Preview continuity, losses and remaining jobs
  C->>M: Confirm plan
  M->>S: Reach safe boundary and capture final cursor
  M->>T: Stage validated state without autonomous actions
  alt Target ready and source fenced
    M->>M: Commit new binding revision once
    M->>T: Activate and verify
    M->>S: Retire after confirmed success
    M-->>C: Publish new binding and lineage
  else Pre-commit failure
    M->>T: Discard inactive staging
    M->>S: Resume only after ownership is clear
    M-->>C: Report failure and retained source
  end
```

Persist the journal before each irreversible step. Compare the expected binding
revision at commit. Reject old-generation writes and late results. Keep source
history with its original origin. After a crash, reconcile both endpoints and
the committed revision before advancing. If activation is ambiguous, stop
automatic retries. Never run both agents against the same mutable workspace.

A provider may start work immediately on submission or lack pause and
cancellation. Wait for confirmed completion or cancellation before creating
an active successor. If this cannot be established, block the move. A separately
confirmed fork into an isolated workspace is a different operation.

### Terminal and desktop continuity

```mermaid
flowchart LR
  session["Session"] --> binding["Execution binding"]
  binding --> worker["Terminal worker"]
  worker --> p1["PTY 1 and shell"]
  worker --> p2["PTY 2 and command"]
  binding --> desktop["Desktop session"]
  binding --> hosted["Optional provider terminal or viewer API"]
```

Keep the worker attached for same-host reattachment. A verified CRIU tree with its dedicated PTY owner or a compatible whole-VM
snapshot can include its guest terminals. For other moves offer a fresh shell
in the mapped directory with labeled historical scrollback, or explicitly keep
the original terminal attached to the old host. Never present scrollback as a
live shell. Rebind desktops using the [desktop rules](desktop.md).

## Acceptance matrix

Exercise every registered source and destination combination in both directions,
including different agents on the same environment. Require a deterministic
plan or a precise blocked reason. Test interrupted transfers, context truncation,
expired grants, duplicate requests, reconnects, stale events, conflicting files,
unavailable provider APIs and failures before and after binding commit. Verify
one active writer, preserved history and no duplicate provider job.
