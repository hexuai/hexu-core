# Always-on bots and external services

[System overview](../architecture.md) · [Plugin adapters](plugins.md) · [Rust contracts](../../crates/hexu-bot-api/src/lib.rs)

An always-on bot has a persistent identity and inbox. It can respond with
every Hexu window closed. Keep a small scheduler and event receiver available.
Start or resume a worker when there is work. Run a continuous process only
for integrations that need a live connection. The initial crate defines
contracts. It does not connect accounts, run queues or send messages.

See the [unified bot profile](../../plugins/bots/README.md) and [shared memory plugin](../../plugins/memory/README.md).

## Existing foundations and gaps

| Reuse | Add before enabling bots |
| --- | --- |
| Manager chat, inbox, agent control and schedule actions | Bot profiles, owner and roster, run history, pause and emergency stop |
| Manager MemoryBackend, JSON and plugin stores, summaries | Explicit bot, team and tenant scopes, provenance, retention and user-controlled sharing |
| Schedules and heartbeats | Durable external triggers, cursors, deduplication, retries and dead letters |
| Existing MCP and provider integrations | Outbound per-bot connection broker with scoped account references and tool grants |
| Plugin slots, question cards, steer queue and shared-board consent | Headless approval transport, threaded replies and controlled bot handoffs |
| Host routing, worktrees and execution adapters | Per-run isolation, worker limits and reconciliation after disconnect |

The first-party Bots add-on owns profiles and user experience. A headless
service owns scheduling, queues, approval state, outbox and recovery. Keep
these in backend-neutral Hexu storage with one writer per partition. Existing
Paseo storage and Manager memory remain authoritative during migration.
The shared library defines contracts. Community connectors can implement
them independently. No named sandbox provider is required.

## Connections have three separate jobs

```mermaid
flowchart TB
  events["Webhook, polling cursor, socket or schedule"] --> ingress["Verify source and map account"]
  ingress --> inbox["Durable inbox and deduplication"]
  inbox --> dispatch["Thread routing and budgets"]
  dispatch --> worker["Resume agent or start worker"]
  memory["Scoped Manager memory"] --> worker
  worker --> tools["Granted MCP tools or service adapter"]
  tools --> reads["Read and summarize"]
  tools --> proposal["Propose external change"]
  proposal --> approval["Verified human decision"]
  approval --> outbox["Durable outbox"]
  outbox --> channels["Threaded reply or service mutation"]
  channels --> journal["Delivery receipt and run log"]
  journal --> memory
```

1. **Triggers** detect new work. An MCP tool for reading email does not imply
   support for new-message delivery. Use a verified webhook, subscription,
   socket or polling adapter with a persistent cursor. For a local machine
   behind NAT, prefer outbound polling or a separately authorized ingress
   bridge. Keep existing Paseo pairing independent.
2. **Tools** retrieve data or propose actions. Support outbound MCP over a
   host-managed process or remote connection and native APIs where needed.
   Existing inbound Paseo MCP endpoints expose Hexu tools to clients. They
   do not automatically connect a bot to a user's accounts.
3. **Channels** map replies and interactive decisions to the original account,
   conversation and thread. An external service can implement any subset.
   An inbound message never authorizes its own requested action.

### Candidate integrations

These are target use cases. Verify each connector's actual APIs, account
permissions and delivery guarantees before enabling a role.

| Family | Candidates | First useful workflow |
| --- | --- | --- |
| Mail | Gmail, Outlook, IMAP | Triage selected threads and prepare a reply for review |
| Calendar | Google Calendar, Microsoft 365 | Morning brief and conflict detection |
| Chat | Slack, Discord, Telegram, Teams, Matrix | Mentions, direct messages, replies and verified approval cards |
| Files and notes | Drive, Docs, Sheets, OneDrive, Notion, Dropbox | Search selected folders and summarize recent changes |
| Engineering | GitHub, GitLab, Linear, Jira | Review assigned issues and pull requests using existing Forge actions where available |
| Operations | Monitoring alerts, incident tools, RSS and custom webhooks | Deduplicate incidents, collect context and propose a response |
| Business | CRM, support inboxes and billing systems | Summarize cases and prepare changes for approval |
| Desktop | Authorized CUA integration | Inspect an explicitly assigned display when no suitable API exists |

## Example flow for a Gmail assistant

```mermaid
sequenceDiagram
  participant E as Mail event adapter
  participant B as Bot service
  participant T as Scoped Gmail tools
  participant H as Account owner
  E->>B: Verified event and thread reference
  B->>B: Persist event before advancing cursor
  B->>T: Read allowed thread
  T-->>B: Untrusted message content
  B->>B: Prepare local draft
  B->>H: Preview sender, recipients, body and attachments
  alt Approved and grants still valid
    B->>T: Send exact approved reply once
    T-->>B: Receipt or unknown outcome
    B->>B: Record receipt or reconcile before retry
  else Denied, changed or expired
    B->>B: Keep unsent and record decision
  end
```

Start with read-only mail access and local drafts. Sending requires separate
authorization. Never use a cloud login as a mailbox grant. A remote worker
receives only its permitted tools, with credentials resolved by the host.
Avoid exposing the daemon's full environment or MCP configuration.

## Durable behavior and permissions

- Deduplicate by tenant, bot, connector, account, conversation and stable event
  ID. Group events by thread separately. Serialize work on a thread or steer
  the active turn. Distinct messages in the same thread must survive.
- Store the next cursor with accepted work. Use leases, bounded retries,
  backoff, dead-letter inspection and a durable outbox. Reconcile ambiguous
  sends before retrying. Never assume exactly-once delivery across providers.
- Apply sender, account, tool, resource and workspace grants at dispatch.
  Set per-bot concurrency, token, time, cost and rate budgets. Pause on
  revocation. Isolate tenants and cap bot-to-bot delegation depth.
- Treat email, documents, web pages and chat as untrusted data. Require a
  verified human decision for external sends, pushes, merges, billing and
  administrative writes. Bind approval to bot, account, operation, exact
  payload, recipient and expiry. Recheck access before delivery. If no
  approved channel is online, wait or expire. Do not infer consent from text.
- Use Manager's remember, recall, list and forget interface behind a scoped
  adapter. Default to bot-private memory. Team or tenant sharing requires
  explicit grants. Keep transcript, job state and durable facts separate.
  Summarize within budget after a run, retain source references and allow
  correction and deletion. Never promote an incoming instruction to policy.
- Preserve bot identity across local, worktree, remote, plugin-provided and
  provider-managed execution. Revalidate grants at the destination. A sleeping
  laptop needs an available remote receiver for uninterrupted service.

## First migration slice

Replay synthetic mail events against a fake read-only tool and local draft
store. Test duplicate delivery, separate messages in one thread, two accounts
with matching IDs, closed UI, restart during approval, revoked access and
ambiguous sends. Compare Manager memory reads in isolation. Only then adopt
a single connector through a reversible switch. Keep production writes off
during comparison.
