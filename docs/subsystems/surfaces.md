# Plugin surfaces and remaining work

[Review](../repository-review.md) · [Process map](processes.md) · [Adapters](plugins.md) · [Storage](storage.md)

## Read-only plugin inspector

The staged [inspector plugin](../../plugins/inspector/src/lib.rs) consumes
a snapshot from one trusted registry. It reports service versions, selected
providers, unavailable optional services, pins, active lease counts, draining
state, direct dependents and the reverse startup order of affected consumers.
A host can supply filtered grant labels. Unknown grants stay distinct from
an explicitly empty set. The plugin receives no service handles or credentials.

```mermaid
flowchart LR
  host["Authorized host scope"] --> snapshot["Registry snapshot"]
  policy["Host-filtered grant labels"] --> snapshot
  snapshot --> inspect["Inspector plugin"]
  inspect --> impact["Pins, leases and dependency impact"]
  impact --> report["Offline HTML and JSON"]
  impact -. planned .-> console["Desktop, CLI and mobile views"]
  console -. request a change .-> guard["Live authorization and unload checks"]
```

Generate an offline report using only temporary databases.

```sh
mkdir -p exports
cargo run --quiet --locked -p hexu-memory-plugin --example storage -- --html > exports/inspector.html
cargo run --quiet --locked -p hexu-memory-plugin --example storage -- --json > exports/inspector.json
```

Select `notes` to trace the impact through `documents` and `memory` to
`assistant`. Select `assistant` to see scoped grants and a missing optional
channel. `preview` holds a sample lease and `acl` is pinned. These are actual
instances in the [example](../../fixtures/storage.json). No running product
daemon is contacted. A snapshot captures one moment. Require live host
authorization for access and recheck blockers immediately before unload.
The demo grants no mutation or force-unload operation.

## Existing and proposed entry points

The current desktop `src/plugin_slots.rs` accepts `message`, `new_session`
and `model_selector`. The SDK also has pages, settings, composer items,
Manager actions and slash commands in `hexu-server/scripts/plugin-host/hexu.d.ts`.
Keep those entry points. The staged [slot parser](../../crates/hexu-plugin-api/src/surfaces.rs)
adds the following placement names under `hexu.slot.v1.<name>.<key>`.

| Proposed slots | Examples and limits |
| --- | --- |
| `command_palette`, `sidebar`, `workspace_menu`, `session_menu` | Open a plugin, trigger a reviewed workflow, preview a move. Bind the selected origin and resource at invocation |
| `timeline_card`, `inbox` | Render task, file, reply or approval summaries. The host owns decision controls, signer identity and the exact pending payload |
| `inspector`, `status_bar` | Show provider health, grants, spend and blocked actions. Expensive queries stay off the frame thread |
| `terminal_toolbar`, `desktop_toolbar` | Request takeover, hand back or view status. Input requires an independent live lease |
| `share_target` | Select an attachment, workspace or conversation on desktop and mobile. Preview and confirm destination and scope |

The parser filters by client support and explicit host permission per instance.
It ignores malformed and unknown declarations. Keys are local to the plugin.
These names have no product renderers yet. An adapter may offer a regular page
when a placement is unavailable. Never infer a server grant from a visible
button. Native approval, device permission and credential dialogs stay under
host control.

## What to build next

Priorities below are recommendations for the parallel migration. They reflect
the [roadmap workstreams](https://github.com/hexuai/hexu/blob/main/docs/research/next-wave-workstreams.md)
and the additional always-on, multi-host and recovery requirements. Many
individual features exist. The missing piece in each row is shared behavior
across clients, plugins and backends.

| Priority | Shared service or plugin | Surface and first acceptance test |
| --- | --- | --- |
| P0 | Deployment and plugin lifecycle | Extend the inspector with host health, adapter compatibility, effective settings, revision diff and rollback. CLI JSON and desktop preview must agree on the blockers for a disabled store or guest |
| P0 | Account connections, scoped secrets and grants | Extend MCP settings and device revocation with per-account references, consent, expiry and per-bot/tool/workspace access. Revocation stops a queued call before dispatch |
| P0 | Approval inbox, notification delivery and audit | Reuse Manager inbox, async questions and advisor signals. One action ID across desktop, CLI, mobile push and channel cards. Approve once, invalidate stale cards, show the receipt after restart |
| P0 | Transactional jobs, trigger ingress and outbox | Share scheduler, webhook verification, polling cursors and retry policy across Bots, Forge and schedules. Expose pause, drain, dead letters and reconciliation. Replay duplicate delivery without repeating an external action |
| P0 | Host inventory and route diagnostics | Extend status, doctor and SSH tools with stable origins, negotiated roles, route, last success and actionable failure stage. Test one host via direct, SSH, Tailscale and relay with no duplicate session |
| P0 | Worker ownership and recovery | Extend terminal handoff and freeze with a session inspector, process owner, checkpoint eligibility, blockers and destination preview. Distinguish live reattachment, restore and logical handoff before confirming |
| P1 | Data administration and retention | Reuse storage views. Add namespace owner, schema, backup, verified restore, deletion, export and index repair. Show all readers and the rollback point before switching providers |
| P1 | Search and knowledge | Share a scoped query API across transcript search, memory, attachments, workspaces and plugin entities. Return provenance and remove deleted or unauthorized hits before displaying results |
| P1 | Bot directory and collaboration | Add contacts, DMs, channel membership, handoffs and run history on top of shared-board consent. Test a handoff without sharing private memory or delegating credentials |
| P1 | Provider inventory, usage and budgets | Unify account health, model availability, usage, cost estimates and enforced limits. Show budget remaining before a run. Keep private cloud billing separate |
| P1 | Files, artifacts and workspace transfer | Share chunked delivery, diff cards, exports, snapshots and checkpoint artifacts. Resume interrupted transfer and confirm the destination before applying changes |
| P1 | Desktop, voice and accessibility | Separate capture, input, display, transcription and speech adapters. Expose a viewer tab, microphone state, keyboard navigation and takeover indicators. Test viewer disconnect during human control |
| P2 | Plugin publishing and diagnostics | Add SDK conformance packs, package provenance, per-role compatibility checks, preview tools, redacted logs and crash recovery. A community submission can be tested without granting host access |
| P2 | Workflow templates and event subscriptions | Compose approved schedules, reviews, commands, file events and channel actions. Preview effects and bound retries, fan-out and bot-to-bot loops |

## One operation across surfaces

```mermaid
flowchart TB
  source["Plugin contribution or trusted host action"] --> scope["Resolve host, workspace, actor and operation"]
  scope --> ui["Desktop and web"]
  scope --> cli["CLI and structured events"]
  scope --> mobile["Mobile and notification deep links"]
  scope --> external["Manager, MCP and channel adapters"]
  ui & cli & mobile & external --> broker["Server validates grants, current state and request ID"]
  broker -->|read| result["Scoped result"]
  broker -->|effect| review["Host-owned preview and approval"]
  review -->|approved and still authorized| execute["Execute and reconcile receipt"]
  review -->|expired or denied| stop["No effect"]
  execute --> result
```

Publish versioned action schemas for supported clients. Include resource
identity, effect class, required grant, input and output schemas, cancellation
and retry semantics. Negotiate support per connection. Keep credentials,
policy overrides and final approval checks out of plugin-provided UI.
The first end-to-end target is a read-only inspection operation. Follow it
with an approval that survives reconnect before enabling outbound bot actions.
