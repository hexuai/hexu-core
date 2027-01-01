# Storage plugins and data ownership

[Process map](processes.md) · [Repository evidence](../repository-review.md) · [Memory service](../../plugins/memory/README.md)

A deployment chooses a provider **per data owner and workload**. Memory,
timelines, task queues, statistics and recording each own their data model.
SQLite is one reusable engine. Sharing an implementation gives no rights
to another consumer's store. Do not expose a global database connection.

## Runnable plugin graph

```mermaid
flowchart LR
  op["Example operator"] -->|inspection.report| inspect["Inspector reads host snapshot"]
  client["Example assistant"] -->|memory| mem["Memory service"]
  mem -->|memory.access| policy["Pinned grant policy"]
  mem -->|memory.store| docs["Memory record adapter"]
  docs -->|storage.records| notes["SQLite instance: notes"]
  preview["Example preview client"] -->|storage.records| cache["SQLite instance: cache"]
  notes --> n[("Private notes file")]
  cache --> c[("Private cache file")]
```

Run the [deployment](../../fixtures/storage.json) against temporary directories.

```sh
cargo run --locked -p hexu-memory-plugin --example storage
cargo test --locked -p hexu-storage-sqlite-plugin -p hexu-memory-plugin
```

- [storage.records v1](../../crates/hexu-storage-api/src/lib.rs) has opaque
  values, atomic create-if-absent and single-key replacement, idempotent deletion and ordered
  pages using an exclusive cursor. Tenant, namespace and key are separate
  fields. The trusted owner assigns partitions. They provide no authorization.
  A scan spanning pages has no snapshot guarantee.
- [storage-sqlite](../../plugins/storage-sqlite/src/lib.rs) is an optional
  bundled SQLite provider. The host maps each instance to a dedicated private
  directory. It owns `records.sqlite` and a cooperative writer lock. It checks
  the application ID and schema version before reopening a store. Use trusted
  local filesystems with working locks and private directories. This lock
  coordinates cooperating instances only. Never point it at an existing app
  database. The provider uses synchronous calls. Schedule them off hot paths.
- [memory-records](../../plugins/memory-records/src/lib.rs) owns the versioned
  memory document, pagination and case-sensitive substring recall.
  [memory-policy](../../plugins/memory-policy/src/lib.rs) is an exact,
  deny-by-default in-memory grant set. The host must supply grants again on
  restart. Give callers the scoped memory interface only. Direct access to
  the underlying store would bypass it. The optional index becomes a required
  dependency while attached so it cannot disappear during writes.
- Both storage consumers in the example use the same keys. The preview store unloads
  independently of the memory graph. Restart reopens both stores. The tests
  cover an independent process contending for the same writer, revocation,
  isolation, deletion, paging, failed mounts and unsupported schemas.

## Provider selection beyond records

```mermaid
flowchart TB
  m["Memory or cache"] --> r["Record API"]
  b["Bots, sessions and receipts"] --> t["Transactions and conditional claims"]
  e["Timelines and worker replay"] --> j["Ordered journal and cursors"]
  s["Search and recall"] --> i["Text or vector index"]
  f["Attachments, recordings and checkpoint images"] --> o["Blob and artifact APIs"]
  r --> sq["SQLite records plugin"]
  r -. possible .-> pg["PostgreSQL adapter"]
  t -. planned .-> pg
  t -. planned .-> q["Embedded transactional adapter"]
  j -. planned .-> log["Persistent log adapter"]
  j -. verify semantics .-> live["SpacetimeDB or another live provider"]
  i -. planned .-> index["Local or external index"]
  o -. planned .-> fs["Private files or object storage"]
```

Only the solid records path has a concrete provider in this workspace.
PostgreSQL, SpacetimeDB and other engines are candidates. Require a provider
to demonstrate the requested behavior. A live subscription needs a defined
snapshot boundary, resume cursor and gap recovery. A bot queue needs durable
deduplication, atomic claim, expiry, generation fencing and reconciliation.
A session needs an atomic binding change. A checkpoint needs durable artifact
verification and exclusive activation. A plain record read followed by a write
provides none of these. Keep SQL dialect, migrations, connection pools,
replication and database credentials behind the selected provider. Keep
credential vaults and device keys behind dedicated secret interfaces.

## Cutover for one owner

```mermaid
stateDiagram-v2
    [*] --> Inspect
    Inspect --> Blocked: missing contract or unknown schema
    Inspect --> Compare: verify owner and all readers
    Compare --> Compare: shadow reads and compare fixtures
    Compare --> Quiesce: parity and rollback ready
    Quiesce --> Stage: stop writes and capture consistent snapshot
    Stage --> OldOwner: validation failed before switch
    Stage --> Switch: verify keys, receipts and high water marks
    Switch --> NewOwner: atomically fence old generation
    Switch --> Reconcile: commit status unknown
    NewOwner --> Reconcile: rollback requested after writes
    Reconcile --> OldOwner: replay delta and confirm exclusive ownership
    Reconcile --> NewOwner: confirm new generation
    Blocked --> [*]
    OldOwner --> [*]
    NewOwner --> [*]
```

Retain the old reader during comparison. Use an owner-supported export or
consistent backup including committed WAL data. Preserve ID mapping, schema
reader floors, timestamps, tombstones and retention policy. Invalidate
rebuildable caches separately. A switch of backend, relay or storage provider
is never implicit authorization to copy another owner's data. No migrator
runs from this prototype.
