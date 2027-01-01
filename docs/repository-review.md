# Shared ownership review

[Code map and verification status](code-map.md) · [Process map](subsystems/processes.md) · [Storage contracts](subsystems/storage.md) · [Migration gates](development.md#strangler-migration)

This read-only review covers the 12 local Git checkouts, the product
[roadmap](https://github.com/hexuai/hexu/blob/main/docs/roadmap.md) and the
mobile workspace inside hexu-ui. It follows shared service boundaries,
persistent data, process ownership, packaging and compatibility. It is a
source review, with executable checks for the staged contracts and fixtures.
It does not certify live deployments. The top-level ios and android folders
are empty. Five uninitialized submodules in hexu limit source coverage for
alias, cleanup, daybreak, subscriptions and yolo.

## Highest priority before cutover

1. **Resolve the same home across installations.** CLI and umbrella installer
   share `paseo_home.rs`. They handle `server/paseo`, the older `paseo` link
   and the upstream home. UI `install/paseo_home.rs` still checks the older
   link and upstream fallback. `src/places.rs` uses that resolver. Common
   setups can converge via the upstream alias. A split or custom installation
   needs an explicit preflight. Compare real directories, overrides, legacy
   links, Windows junctions and owner locks. Preserve whole-directory aliases,
   WAL files and the same pairing identity. Refuse conflicting writers.
2. **Inventory readers before changing schemas.** Several UI features bypass
   the daemon for local reads. Manager consumes desktop accounting data.
   Preserve read-only adapters until typed APIs cover headless and remote
   hosts. A missing data source must report unavailable rather than zero.
3. **Separate endpoint from identity.** The UI stores TP3 snapshots by URL
   under the Paseo home. A tunnel can change ports or reuse a port for
   another backend. Bind future snapshots to authorized tenant, stable host,
   backend, principal or grant scope, schema and epoch. Test two routes to
   one host, one route to two hosts, revoked access and stale reconnects.
4. **Check both plugin roles against the shipped release.** UI fallback
   Manager bundle version 10 and umbrella version 11 initially differed in four packed
   files. UI revision `cac4b73` brought both to version 11 and only the manifest media field differs. A changed
   file alone does not establish a behavioral defect. The server packaging
   test expects a missing Paseo WASM bridge. Verify paired versions before
   enabling either role and keep the existing loader selectable.
5. **Identify the only owner allowed to perform each effect.** A backend
   switch must keep pairing, schedules, bot deliveries, pending approvals,
   worker generations and recorders from activating twice. Compare reads,
   reconcile acknowledgements, then switch one writer at a time.

## Shared state across current processes

```mermaid
flowchart LR
  ui["Desktop UI"] -->|writes| stats[("statistics.db and prices")]
  mgr["Manager statistics RPC"] -->|reads| stats
  mgr -->|separate backend| mem[("Manager memory.json or plugin")]
  cli["CLI and installer"] -->|resolve aliases| home["Paseo home"]
  ui -->|resolve aliases| home
  home --> db[("paseo.db")]
  daemon["Paseo worker"] -->|owns migrations and writes| db
  ui -->|local history and import reads| db
  ui --> cache[("Timeline, graph and snapshot stores")]
  daemon --> sched[("Schedules and host files")]
  daemon -->|events| sink["Parquet writer"]
  sink --> spool[("SQLite spool then finished files")]
  worker["Terminal worker"] --> state["Ownership record, endpoint and replay"]
  daemon -->|reattach| state
```

## SQLite and adjacent data

Paths are relative to the named checkout. The first column identifies the
owner to consult before migrating a reader or writer.

| Owner and evidence | Other consumers and migration test |
| --- | --- |
| hexu-paseo `docs/data-model.md` and `packages/server/src/server/database/internal/` | Agents, workspaces, timeline, queues, receipts, subscriptions, access control and MCP data share `paseo.db`. Preserve schema modules, minimum reader versions, atomic writes, WAL checkpoint thread and backup consistency. Test retries with unfinished receipts |
| hexu-ui `src/timeline_cache.rs` and `src/paseo_tables.rs` | Local daemon tables are read-only. `timeline-cache.db` is a separate compressed LRU. Compare busy, incompatible layout, remote and offline fallback without blocking a frame |
| hexu-ui `src/scratch.rs`, `compaction.rs`, `fs_stats.rs`, `session_import.rs` and `agent_data.rs` | History and provider handles affect attribution, archive visibility, compaction and duplicate import detection. Provider-owned databases such as `opencode.db` require independent read-only adapters |
| hexu-ui `src/client/snapshot.rs` and `agent_graph/store.rs` | `tp3-snapshot-cache.db` lives under the Paseo home and uses URL keys. `agent-graph.db` uses server and agent ID. Test same agent ID across hosts, switches and stale epochs |
| hexu-ui `src/statistics/store.rs` and `statistics/prices.rs` | Statistics persist after transcript deletion. Manager `server/statistics.ts` reads `statistics.db` and `model-prices.json` and mirrors pricing rules. Preserve file offsets with usage in one transaction. Compare tier, alias, cached token and missing price fixtures. Keep estimates separate from billing |
| hexu `plugins/parquet/writer/src/main.rs` | `queue-v2.sqlite` is a durable recorder spool. Its exclusive lock, WAL and full synchronization protect pending work. Crash between enqueue, file finalization and acknowledgement must preserve the recorder's recovery behavior |
| hexu-paseo `packages/app/src/runtime/replica-cache/` | Upstream clients use platform-specific replica stores. Check schema, server scoping, invalidation and resume independently of Hexu desktop and mobile |
| hexu `plugins/manager/server/memory.ts` and hexu-paseo `server/schedule/store.ts` under `packages/server/src` | Manager already supports JSON and plugin RPC. Schedules use atomic files. Export categories, source, timestamps, summaries, trigger ownership and run history explicitly. The staged memory document alone cannot represent all Manager metadata |

## Other shared responsibilities

| Checkout and evidence | Boundary and parity requirement |
| --- | --- |
| hexu · `docs/roadmap.md`, `plugins/`, `installer/src` | Package first-party extensions and distribute matched assets. Treat Forge, worktrees, schedules, consent, scoped secrets, approval cards, speech, desktop control and checkpoint drivers as reusable services. Preserve Manager's optional integration with external sandbox plugins |
| hexu-cli · `src/trust.rs`, `ws.rs`, `ssh/`, `daemon/delegate.sh` | Trust roots, proxy policy, SSH launch, daemon liveness and resource delegation extend beyond a WebSocket. Compare corporate roots, offline environments, restart identity and cgroup limits. Share URL handlers and registration scripts with UI and installer |
| hexu-ui · `build.rs`, `manager-files.txt`, `src/plugin_aot.rs` and `mobile/src/lib.rs` | Packaged Manager can come from an override or fallback. Mobile imports desktop protocol and TP codecs but has its own relay client and app lifecycle. Exercise reconnect, pairing, backgrounding and partial capabilities. Keep rendering, native key stores and permission prompts platform-owned |
| hexu-server · `src/gateway.rs`, `backend/paseo.rs`, `server.rs` and `scripts/` | Loopback byte forwarding, sibling release lookup, backend lifecycle, SDK adapters and staging are distinct concerns. Test symlinked launcher, changing worker port and precompiled guest availability. Existing non-loopback listeners and local IPC remain Paseo-owned |
| hexu-paseo · `packages/protocol/src/turbopaseo-node.ts`, `packages/server/src/terminal/`, `server/daemon-keypair.ts` and `services/forge-registry.ts` under the server source | Match shared-memory ring layout with UI `daemon_socket.rs` in addition to wire fixtures. Preserve pairing, host identity and terminal reattachment. Coordinate Forge polling with the first-party plugin and bot webhooks to avoid duplicate actions |
| hexu-core · `crates/hexu-network`, `hexu-plugin-api`, `hexu-storage-api` | Socket wrappers do not cover client trust, session resumption or replay policy. A registry binding does not confer a grant. A record API cannot replace transactional stores. Keep parity checks until each consumer switches |
| hexu-backend · `sessions/mod.rs` and `storage/` | The staged generation check needs durable compare-and-switch plus external fencing. Keep logical identity independent of worker PID, host migration and backend handles |
| hexu-runner · `recovery/mod.rs`, `journal/` and `terminal-worker/` | Transition checks require real durable evidence. Test stale workers, replay gaps, crash during restore and shared PTY blockers before claiming process continuity |
| hexu-cloud · private control plane | Keep hosted identity, provisioning and billing separate from device pairing, worker grants and local cost estimates. No private deployment data belongs in shared fixtures |
| hexu-plugins · `CONTRIBUTING.md` | Community review, installation, granting capabilities and activation are separate. Require a reproducible build, declared data use and tests per SDK role |
| brand · `README.md` and `logo/` | Keep original design assets and generated variants together. Distribute versioned assets to consumers at build time |
| site · `brand-source.json` and `build.ts` | Website brand pins, plugin cards, installer source and platform release selection are distribution inputs. Check artifact availability, pinned assets and links independently of runtime plugin availability |

## Repeat the checks

Run from hexu-core. The review script prints local revisions and returns 1
for differences or unavailable inputs. Review differences individually.
Do not overwrite files to make the comparison green.

```sh
./scripts/review-boundaries.sh
./scripts/check-sync.sh
./scripts/check-sync.sh --include-ui-settings
./scripts/check-wire.sh
cargo test --locked -p hexu-plugin-api --test examples -- --ignored
```

The base sync and cross-language wire fixtures passed at review time. The
optional UI settings comparison still flags the missing `directory-shadows` entry
after the `worktrees-root` description converged. The registration scripts and
URL handler match across the three installer copies. The review script
checks selected source pairs and file presence. Live process, deployment,
schema and permission tests are separate migration gates.
