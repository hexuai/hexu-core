# Harnesses, event history and learning

[Ownership review](../code-map.md) · [Storage](storage.md) · [Usage](usage.md) · [Migration](execution.md) · [DeepSeek Harness review](deepseek.md)

**Retain every authorized original indefinitely for an archive-enabled source.**
Compact how much a model sees and how cold data is encoded. A summary must
never silently replace the source. Archive import, attaching a session and
resuming execution are three independently authorized operations.

## Independent adapters

```mermaid
flowchart TB
  session["Logical Hexu session"] --> harness["Harness plugin and account"]
  session --> origin["Backend and stable host"]
  harness --> sources["Independent source adapters"]
  harness --> exec["Execution binding and generation"]
  sources --> acp["ACP list, load or live events"]
  sources --> db["Provider SQLite snapshot or file logs"]
  sources --> remote["Cloud export, job API or event stream"]
  exec --> worker["Hexu-owned worker"]
  worker --> local["Local, worktree or sandbox"]
  worker --> self["Self-hosted remote Hexu"]
  worker --> hosted["Hexu Cloud remote environment"]
  exec --> vendor["Harness-managed remote environment"]
  vendor --> job["Opaque provider handle and cursor"]
  acp & db & remote --> archive["Authorized observation archive"]
```

[ExecutionBinding](../../crates/hexu-backend-api/src/harness.rs) separates
harness, adapter, execution ID, generation, parent, environment, native
handle and negotiated support. A launcher and the provider job it starts
get distinct bindings. A remote Hexu-owned worker can support checkpoints
after preflight. A vendor-owned job uses only advertised controls, even if
a local launcher has a PTY. Remote transport, billing account, model vendor
and execution owner are independent. Private or shared workspaces require
separate explicit grants. Never infer remote support from the harness name.

### Adapter backlog

Each row is a target for fixtures and capability negotiation. None implies
that all versions offer history or remote execution.

| Harness family | First sources to check | Important distinction |
| --- | --- | --- |
| Grok Build, Grokbot | CLI history, supported exports, account events and usage sources | Keep separate harness IDs. Check Grok Build managed environments per account. Channel messages can span multiple jobs |
| Pi and OMP | Existing Paseo provider adapters, branch metadata and native histories | Preserve distinct variants, forks, parent and tool identities |
| OpenCode | Existing adapters, optional ACP, supported API and read-only SQLite | Detect schema before reading. The UI checks `session_v2` or `session`. Its usage reader selects assistant rows and tool parts only. A complete importer also needs user messages, every part, metadata and attachments |
| Codex | App-server, rollout files, archived logs and authorized remote job API | Link archived and live observations, subagents and cloud jobs. Keep provider account and event-time model |
| Copilot, Gemini | ACP where negotiated, provider-specific files and exports | Listing, loading history and resuming each require separate support. Expose incomplete captures |
| Antigravity (AGY) | Provider plugin, summary databases and available remote exports | A summary is partial evidence. Probe remote session and artifact support independently |
| Claude | Native sessions, subagent logs, CLI and available cloud handles | Preserve cache write duration, branches, corrections and provider execution IDs |
| Microagent and additional harnesses | Native logs, existing UI parsers, new plugin-defined readers | Memory and usage are different observations. An unknown type keeps its native name, schema and approved payload |

Apply the same separation to DeepSeek Harness, external backends, devices
and future providers. Register any number of `history.source` instances.
Expose one ingestion binding for each approved source and stream. Many
bindings can share an archive without a global default source. A production
scheduler multiplexes those bindings over bounded workers. Avoid a process
or persistent connection per historical session.

## Event ingestion and preservation

```mermaid
flowchart TB
  S["Harness sessions, ACP, files, APIs and databases"] --> P["Source plugins"]
  H["Host, runner, PTY, plugin and workspace events"] --> P
  X["Webhooks, chat, tools, usage and approvals"] --> P
  P --> A["Bind origin, scope, retention policy and source schema"]
  A --> N["Normalize while preserving native fields"]
  N --> V["Validate identity, revision and provenance"]
  V -->|accepted| L[("Immutable history and original references")]
  V -->|gap or conflict| G["Hold cursor and reconcile"]
  L --> R["Rebuildable projections"]
  R --> T["Timeline, search and exports"]
  R --> U["Accounting, diagnostics and outcomes"]
  R --> C["Compacted context and source citations"]
  C --> M["Reviewed memory candidates"]
  M -->|explicit write grant| D["Scoped memory"]
```

The [event API](../../crates/hexu-history-api/src/lib.rs) and
[history plugin](../../plugins/history/src/lib.rs) implement the first
storage and batch boundary. Tenant, backend, stable host, store, stream,
native ID and revision form a structured identity. Store IDs must distinguish
accounts and installations. Retain source type, schema, optional timestamp
and sequence, metadata, payload, original reference and typed evidence
links. Use source-specific qualified kinds when a mapping is unavailable.
The live daemon bridge does not require an agent or session. Additional
normalized fields belong in versioned schemas. Unsupported new envelope
versions require an upcaster or quarantine before advancing the cursor.

| Family | Additional fields to preserve when available |
| --- | --- |
| Conversation | Session, participant, branch, turn, part, parent, tool call and result IDs, edits, compaction boundaries, model and provider |
| Execution | Attempt, owner, job, generation, status, exit, worker lease, command, resource samples and checkpoint linkage |
| Workspace and work product | Workspace, worktree, revision, diff, attachment, file identity, media metadata and artifact references |
| External event | Account, connector, native delivery ID, conversation, thread, sender, causal links and receipt |
| Control and operations | Plugin instance and version, authorization decision, setup, dispatch outcome, reconnect, source lag and gap reason |
| Usage and statistics | Request attempt, model, price revision, cache buckets, tool durations, counters and units |

Sources may be append streams, snapshots, periodic polls, callbacks or bulk
exports. Preserve partial order per source. Use causal links and reconcile
clock skew explicitly. A native event, its ACP rendering and a daemon
projection may represent the same turn. Retain all observations. Use a
separate alias or correlation projection to select one canonical attempt.
Never merge based solely on prompt text, CWD, timestamp or matching bare IDs.
Represent ambiguous matches for review. Preserve edits and deletion notices
as revisions. Historical replay must not trigger bot actions, tools,
billing, notifications or execution.

## Partial import and recovery

```mermaid
sequenceDiagram
  participant S as Source
  participant I as Ingestion worker
  participant A as Private archive
  participant C as Cursor owner
  I->>S: Read bounded batch from committed cursor
  S-->>I: Events, completeness and next cursor
  alt Gap or incorrect source
    I-->>C: Stop and retain previous cursor
  else Valid batch
    loop Each observation
      I->>A: Atomic insert by identity
      A-->>I: New, identical duplicate or conflict
    end
    alt Interrupted or conflicting
      I-->>C: Leave cursor unchanged and reconcile
    else All accepted
      I-->>C: Persist next cursor then acknowledge
    end
  end
```

The prototype accepts up to 1,024 events per pull and rejects a repeated
cursor. A successful prefix survives failure. On replay, identical records
are duplicates and a different payload at the same revision is a conflict.
The host owns cursor persistence. Archive paging is by identity for stable
exports. A chronological timeline needs its own order, epoch, snapshot
boundary, retained ranges and live catch-up. Use one private store per trust
domain. Only trusted host services with archive-wide read rights may access
this prototype. Enforce per-resource authorization before exposing results.

For a production pipeline, bound bytes as well as event count, spool pending
payloads durably, assign per-source quotas and share fair worker pools.
Keep source-specific checkpoints and backoff. Track lag, last success, drops,
truncation, retry and dead letters by source. Detect file rotation and
truncation, database generation changes, missing remote history and cursor
expiry. Never silently acknowledge a hole. Reconcile failed snapshots from
a consistent source cut. Isolate derived feeds to avoid recording loops.

## Long-term retrieval and learning

```mermaid
flowchart LR
  O["Authorized originals"] --> Z["Verified lossless cold segments"]
  O --> E["Turn and tool evidence"]
  E --> S["Session summaries"]
  S --> W["Workspace lessons"]
  S --> B["Budgeted context plus recent turns"]
  W --> Q["Review, correction and scoped publication"]
  B -. expand citations .-> O
  Q -. trace decisions .-> O
  Z -. rehydrate and verify .-> O
```

1. Keep original bytes or a durable artifact reference for approved data.
   Native JSON is a structured view and cannot reproduce arbitrary bytes.
   Preserve unknown fields. Verify checksums, manifests, replicas and restore
   before replacing a hot copy with a compressed cold segment.
2. Build versioned summaries by turn, session and workspace. Every derived
   event identifies the exact source revisions, algorithm, model, budget
   and creation time. Keep recent turns and outstanding questions verbatim.
   Rebuild stale summaries when corrections arrive. Distinguish provider
   context compaction, archive compression and process checkpoints.
3. Extract decisions, rejected approaches, test outcomes, preferences and
   unresolved tasks as candidates. Score by supporting evidence. Require
   grants and review before publishing into Memory. Keep untrusted text
   separate from instructions. Avoid promoting repeated failed actions.
4. Apply consent, data classification and explicit removal across originals,
   cold copies, embeddings, summaries and learned facts. A raw credential,
   clipboard buffer, microphone feed or desktop recording needs separate
   handling. Never capture secrets as ordinary history. Show exclusions and
   incomplete source coverage to the operator.

Run `cargo test --locked -p hexu-history-plugin`. The integration fixture
binds two simulated readers to SQLite and verifies conflict recovery,
isolation, new revisions and summary evidence after restart. Live harness
readers, source correlation, automatic summarization, blob storage,
retention enforcement, durable scheduling and cold backup remain planned.
