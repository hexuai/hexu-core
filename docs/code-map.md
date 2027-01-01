# Code ownership and migration review

[Review of shared dependencies](repository-review.md) · [Process layout](subsystems/processes.md) · [History](subsystems/history.md) · [Plugin surfaces](subsystems/surfaces.md)

## Coverage

Twenty focused source reviews covered the twelve available repositories.
The map below records the recommended destination of each area, evidence
from the inspected revisions, and a check to run before redirecting calls.
The [inventory script](../scripts/map-repositories.mjs) assigns a review
track to every tracked and non-ignored untracked path. It scans recognized
source and test formats for storage, files, processes, events, networking,
extensions and accounting references. Run `node scripts/map-repositories.mjs`
from hexu-core and open `exports/repository-index.html`. The local index
records paths and revisions. Keep it private, as it includes private checkout
filenames. Regenerate after a rebase or when uncommitted changes move.

Path assignment and text matches aid navigation. They do not establish
behavior. The focused reviews trace selected implementations and tests,
without executing production workloads or auditing every line. Vendor trees,
generated inputs and fixtures can contribute to counts. The five uninitialized
submodules have entries only. Top-level mobile directories are empty. The
native shells under hexu-ui/mobile are included. Line references can move
as the product repositories change.

## Resolved findings

All four fixes merged on 2027-01-01 UTC. See the [installer lock fix](https://github.com/hexuai/hexu/pull/465),
[terminal host scoping](https://github.com/hexuai/hexu-cli/pull/37),
[relay socket cleanup](https://github.com/hexuai/hexu-paseo/pull/78) and
desktop package lookup changes in the [CLI](https://github.com/hexuai/hexu-cli/pull/38)
and [installer](https://github.com/hexuai/hexu/pull/466). The table records
the original failure modes and the checks to retain during migration.

| Risk | Evidence and verification |
| --- | --- |
| Fresh installs can skip bundled plugins | `hexu/installer/src/lib.rs:770,847` holds the prefix lock across the child call at 721. `hexu-cli/src/plugins.rs:843` reacquires the same lock via `src/main.rs:199`. A release CLI with a held disposable prefix returned `locked`. Verify actual files and configuration after guided setup |
| Remote terminal wait can report an unrelated local exit | `hexu-cli/src/term.rs:379,531,870` and `src/ws.rs:203`. Match a missing remote terminal against a local cached label, including over SSH loopback. Require verified host identity and an unknown outcome when no matching receipt exists |
| Late relay cleanup can interrupt a newer socket | `hexu-paseo/packages/relay/src/cloudflare-adapter.ts:243,662`. Exercise old socket close and error after replacement. A regression candidate, without attribution to a particular connectivity incident |
| Packaged desktop updates can miss releases | `hexu-cli/install.sh:314`, `src/updates.rs:5,295` and `src/updates/mac.rs:30` select UI assets. `hexu/.github/workflows/packages-release.yml:45,193` publishes packages separately. Test raw and packaged releases arriving at different times |

## Review tracks

Paths in the Paseo rows use `P` for `hexu-paseo/packages` and `S` for
`P/server/src/server`. Paths in desktop rows are under `hexu-ui/src` unless
specified. The suggested service names describe responsibilities. Only the
[workspace inventory](development.md) lists implemented Rust components.

| ID | Code and evidence | Destination and parity gate |
| --- | --- | --- |
| 01 | Client transport · `client/backend.rs:21`, `client/session.rs:271`, `daemon_socket.rs:1198,1923`, `client/relay.rs:163` | Shared headless client plus Paseo codec and route plugins. Keep egui handles and device persistence local. Test host switch with pending mutations, TP3 FD upgrade, proxy decisions and correct TCP versus Unix telemetry |
| 02 | Accounting · `statistics/readers.rs:332,1201`, `statistics/store.rs:138,159,218`, `budgets.rs:193` | Usage source, pricing and host budget plugins. A creation-time watermark can miss late completions beyond the overlap. Publish cached context IDs only after transaction commit. Test failed writes, late completion, DST and closed UI enforcement |
| 03 | History · `state/timeline.rs:620,716`, `transcript_export.rs:62,97`, `compaction.rs:197` | Archive, chronological projection and export plugins. Compare goal and activity hydration after identical pages. Mark stale offline exports. Attribute compaction to the model used at the event |
| 04 | Desktop contributions · `plugin_aot.rs:3325,4365`, `plugin_wasm/client.rs:17,148`, `spydr.rs:1716` | UI host owns tabs, selection and rendering. Isolate risky native evaluation from the shared serial worker. Test Alias-specific WASM restrictions and switching off the Spydr view during an active run. Promote orchestration to a headless service |
| 05 | Devices · `hexu-ui/mobile/src/lib.rs:554`, `state/terminal.rs:683`, `dictation.rs:1466`, `clipboard_sync.rs:258` | Native shells own device permission and input. Bind replay to a terminal generation. Test backgrounding after send, control lease loss, draft recovery and unsupported browser capabilities |
| 06 | CLI · `hexu-cli/src/ws.rs:333`, `headless.rs:132`, `ssh.rs:382`, `plugins/repo.rs:141` | CLI owns arguments, host operations and process exit. Reuse client, transport, settings and package plans. Test NDJSON interleaving, pipe closure, reconnect and user-edited plugins |
| 07 | Installation · `hexu/installer/src/lib.rs:462,643,674`, `hexu-cli/src/plugins/discover.rs:221` | Installer owns atomic publication. Test a daemon-only release over a desktop install, launcher rollback, legacy homes and role-aware discovery. Cover real child commands under a disposable prefix |
| 08 | Server · `hexu-server/src/server.rs:28`, `src/gateway.rs:66,105`, `porffor/gateway.patch:48,75` | Gateway supervises and forwards. Protocol termination and policy need explicit adoption. Test connecting while the real worker port file is absent during reload. A mock keeping the former worker alive cannot establish continuity |
| 09 | SDK and packaging · `hexu-server/scripts/stage-bundled-plugins.ts:26,154,196` and `wasm-package.test.ts:36` | Stage validated role artifacts. DSH Notes exports `lib/client.js` outside the staged code directories. Verify actual staged exports, Hexu-only manifests, paired WASM bridge, headless Manager and clean precompiled cold start |
| 10 | Harnesses · `S/agent/provider-registry.ts:1086`, `S/agent/plugin-provider.ts:531,1123`, `P/plugin/src/server/acp-internal/connection.ts:796` | Preserve built-in, plugin and generic ACP paths. Keep loss of observation separate from remote job completion. Verify resume, tool replay, ambiguous cancel and generation changes |
| 11 | Persistence · `S/session.ts:5014`, `S/agent/agent-storage.ts:1330`, `S/agent/agent-subscriptions/index.ts:1188`, `S/agent/restart-recovery/index.ts:123` | Keep the backend authoritative until durable migration. Inject interruption between history and record removal, edge deletion and notice enqueue, and recovery flag clearing and dispatch. Persist recoverable intent before destructive changes |
| 12 | Execution · `P/server/src/terminal/terminal-worker-process.ts:328,671`, `P/server/scripts/supervisor.ts:508`, `P/server/src/tasks/task-store.ts:280` | Runner owns PTYs, replay and job leases. Test explicit stop versus crash restart, PID reuse and stale input. Validate task ancestors transactionally and bound traversal on existing cycles |
| 13 | Workspace · `P/protocol/src/messages.ts:3653`, `S/workspace-registry-storage.ts:225`, `S/workspace-service-port-registry.ts:55` | Backend owns workspace identity and Git semantics. Runner owns process ports and mounts. Add missing checkout source, PR and slug parity before switching the Rust builder. Preserve projectless identity, archive undo and chunk ordering |
| 14 | Automation · `S/schedule/service.ts:786,950`, `S/agent/agent-messages/delivery.ts:1532`, `S/mcp-server/internal/approvals.ts:70` | Reuse cadence and live cards. Persist job claims, decisions and effect receipts. Test death after claim but before admission, unknown history on retry and changed MCP grants on reconnect |
| 15 | Protocol · `P/client/src/daemon-client-core.ts:614`, `S/sync/handler.ts:97`, `S/server-id.ts`, `S/owner-ipc.ts:124` | Preserve pairing identity and sole relay owner. Test stock and extended handshake, live overlap during snapshot, named pipes, proxies, epoch mismatch and shared subscriber teardown |
| 16 | Upstream clients · `P/app/src/plugins/registry.ts:240,410` and `runtime/replica-cache/sync-persistence.ts:147` | Treat Expo, Electron and desktop-bun as independent hosts. Stage new contributions before disposing previous ones. Test failed upgrades, replica invalidation and gaps on plugin resubscription |
| 17 | Manager and Board · `hexu/plugins/manager/server/schedules.ts:122,179`, `context.ts:62,212` and `shared-board/transport/board.go:516` | Separate schedule selector from destination. Test same names in two workspaces, more than one dashboard page, and failed board delivery after cooldown starts. Reuse scoped grants and durable outbox |
| 18 | Bundled add-ons · `hexu/plugins/agent-freeze/server/service.ts:193`, `cua-driver/index.server.ts:440`, `parquet/server/writer-process.ts:80`, `sortie/server/command.ts:8` | Freeze, desktop, sandbox, review and recorder adapters remain independent. Await cleanup before replacement. Test re-enable, old control streams, stale Forge verdicts and a crash after pipe write but before durable spool acknowledgment |
| 19 | Staging · `hexu-core/crates/hexu-plugin-api/src/registry.rs:295`, `hexu-backend/sessions/mod.rs:33`, `hexu-runner/recovery/mod.rs:37` | Explicit leases protect background work. Persist and fence ownership outside in-memory transition checks. Test interrupted activation, archive replay and offline local use without hosted services |
| 20 | Distribution · `site/build.ts:190,285`, `site/assets/plugins.js:57`, `brand/README.md:35`, `hexu-server/.github/workflows/release.yml:27,222` | Keep brand, listings and release assembly outside runtime. Verify pinned source and plugin revisions, installer precedence, late platform artifacts and per-platform package smoke coverage |

## Migration order

```mermaid
flowchart LR
  A["Confirm four product regressions and fixes"] --> B["Read-only source adapters and parity fixtures"]
  B --> C["Archive, origin linkage and accounting"]
  C --> D["Rebuild search and usage in shadow mode"]
  D --> E["Switch one scoped reader"]
  E --> F["Transfer one writer with rollback"]
  F --> G["Adopt durable workers and external effects"]
```

Prioritize anonymous fixtures and source compatibility first. Gate live changes
on identity, grants, retries and rollback. Keep every route and fallback in the
existing repositories until the owner explicitly adopts its replacement.
