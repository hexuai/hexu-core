# Linux process-tree suspend and restore

[Session migration](execution.md) · [Architecture](../architecture.md)

**Target for eligible Linux executions.** The runner API models preflight and
checkpoint identity. The runner prototype checks recovery ordering. Neither
invokes CRIU yet. A planned reboot needs a successful durable checkpoint
before shutdown. An unexpected power loss cannot recover unsaved memory.

## Choose a boundary at launch

```mermaid
flowchart TB
  coordinator["Backend migration coordinator"] --> supervisor["Runner supervisor outside the dump"]
  supervisor --> worker["Dedicated per-agent process host"]
  subgraph tree["Isolated Linux checkpoint tree"]
    worker --> agent["Agent and descendants"]
    worker --> tty["Dedicated terminal worker and PTY pair"]
    tty --> shell["Shell and jobs"]
  end
  supervisor --> images["Protected checkpoint store"]
  tree --> images
  fs["Matching filesystem snapshot"] --> images
  images --> reboot["Restore after planned reboot"]
  images --> move["Restore on compatible Hexu host"]
```

Hexu's earlier [suspend investigation](https://github.com/hexuai/hexu/blob/main/docs/research/agent-suspend-research.md)
observed a daemon with io_uring, agent pipes crossing the dump boundary and
boot-specific process tracking. Do not assume that a running legacy agent can
be made checkpointable after launch. Keep the shared daemon, gateway, relay
connections and unrelated sessions outside. Place the per-agent parent and
descendants in an isolated process namespace and resource group. Verify actual
membership including detached jobs. Keep both pipe ends and controlling PTY
inside when possible. A shared terminal worker cannot be moved with just one
agent. Require a tested reattachment strategy or report the blocker.

## Preflight and consistency

Use `hexu_core::runner::CriuPreflight` for each source and destination.
Unknown checks block the process-tree path. Probe both systems with the installed
CRIU and container runtime, including current kernel features, CPU instruction
requirements, permissions, PID namespaces, cgroups, user mappings, mounts,
shared memory, open descriptors, timers, unsupported devices and available
space. Recheck after boot, especially following a kernel update.

CRIU images require matching filesystem state. Snapshot the root filesystem,
workspace, volumes and open files consistently with the stopped tree. A Git
diff alone is insufficient. Block unsupported locks, host sockets, external
pipes, GPU contexts or unresolved io_uring use. Explicitly test any inherited
descriptor and its offsets. Prefer reconnectable provider streams outside the
tree. Do not assume established TCP connections, live displays or external
services will survive. See [external descriptors](https://criu.org/External_files)
and [migration requirements](https://www.criu.org/Live_migration).

## Durable suspend and exclusive activation

```mermaid
stateDiagram-v2
  [*] --> Capturing
  Capturing --> Durable: images and filesystem committed
  Durable --> RestoredStopped: verified restore without execution
  RestoredStopped --> Committed: exclusive binding change
  Committed --> Active: resume and verify
  Capturing --> Reconcile: uncertain dump
  Durable --> Reconcile: restore failure
  RestoredStopped --> Reconcile: ownership conflict
  Committed --> Reconcile: uncertain activation
  Active --> Reconcile: ownership lost
```

1. Explicitly request suspend or migration. Drain input and pending writes,
   acquire an exclusive lease, journal the execution generation and prevent
   automatic agent restart or prompt replay. Pause other filesystem writers.
2. Dump with the source left stopped. Check [CRIU final states](https://criu.org/CLI/opt/--leave-stopped)
   because default dump kills the tree and default restore runs it. Verify
   matching images and filesystem snapshot. Persist the encrypted artifacts,
   authenticated manifest, execution ID, binding generation, adapter versions,
   file digests and journal cursor. Flush data and directory metadata before
   publishing the durable marker. Do not allow planned shutdown on failure.
3. For reboot, stop the original after durable commit. Preserve the journal
   outside temporary storage. On boot, wait for storage, keys and mounts before
   scanning committed checkpoints. Suppress ordinary resume for those sessions.
   For another host, authorize the transfer separately, stage artifacts privately,
   verify integrity, remap mounts and keep the source fenced.
4. Restore stopped. Rebuild the registry with the current boot ID, PID and
   birth time. Verify tree membership, resources, journal continuity and the
   exclusive owner before committing a new binding generation. Invalidate
   the old restore claim even if the source later reboots. Resume only the
   committed target. Reconnect streams and confirm progress before cleanup.
5. Reconcile failures against the durable journal. Before commit, resume a
   retained source only after fencing the target. After commit, never blindly
   retry activation or start a second copy. Preserve evidence for recovery.

Images can contain credentials and sensitive memory. Restrict access, encrypt
at rest and in transit, authorize recipients and expire images after use.
Keep them separate from portable conversation exports. Block migration if
policy forbids memory transfer. Use whole-guest snapshots for compatible VMs,
provider snapshots for managed jobs, or explicitly offer native session resume
or context handoff when exact restoration is unavailable.

## Acceptance before enabling

Test an isolated parent, child counter, long command and dedicated PTY.
Verify memory continuity, child relationships and file offsets across a planned
reboot and a second compatible Linux host. Exercise interrupted copy, low disk,
incompatible kernel, lost key, missing mount, duplicate activation, stale source
boot and restore after supervisor failure. Require one writer and no duplicated
side effects. A fresh process replaying conversation history fails this test.
