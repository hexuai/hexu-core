# Bots

Staged first-party specification. The [service flow and connector catalog](../../docs/subsystems/bots.md)
and [Rust contracts](../../crates/hexu-bot-api/src/lib.rs) apply to both modes.
No existing plugin loader discovers this staging folder.

| Mode | Trigger | State | Result |
| --- | --- | --- | --- |
| Development automation | Verified GitHub, Linear or Jira event, schedule or webhook | One task per work item, isolated worktree, remote host or plugin worker | Patch, tests and proposed PR or reviewed action |
| Persistent persona | Roster contact, DM, group mention, email or heartbeat | Stable bot ID, scoped memory and per-thread context | Threaded reply, question or approved handoff |

A deployment may mix modes on one profile. Instantiate dependencies only for
enabled features. Never require chat for a scheduled task or durable memory
for a stateless webhook. The roster shows owner, persona, availability, active
runs and pause controls. Group membership and bot-to-bot forwarding require
consent. Route mentions explicitly, bound handoff depth and keep private DM
history out of group context.

## Configuration

Apply the same OptIns shape at deployment and bot scope. Both start disabled.
Use exact feature intersection. Missing settings stay off. Each named profile
resolves to operator-owned configuration. Unknown references block activation
of the affected feature. Example bot request using the Rust wire shape

```json
{
  "enabled": true,
  "features": [
    {"trigger":"mail-inbox"},
    {"receive":"work-mail"},
    "directMessages",
    {"memory":"private-notes"},
    {"tool":{"connection_id":"mail","account_id":"work","tool":"read_thread"}},
    {"secretRef":"work-mail-read"},
    {"approvalPolicy":"review"},
    {"budget":"small"},
    {"worker":"local"}
  ]
}
```

This profile requests no outbound reply, group access or automatic memory
checkpoint. Enable those separately with `reply`, `groupChannels` and
`memoryCheckpoint`. A memory profile selects namespace, permissions, store,
search engine and retention. A worker profile selects local, worktree,
remote, provider or a generic adapter ID and profile ID. No plugin-specific
worker names are built in.

Intersect allowlists and apply the tighter deployment and bot limits for
time, cost, tokens, concurrency and rate. Approval policy may require review
or deny an operation. Neither profile can waive mandatory host review.
Resolve secret references only for authorized connectors. Never inject all
host credentials. Reevaluate policy on change and before each side effect.
The Rust contract implements feature intersection. Durable orchestration,
profile resolution and the roster remain planned.
