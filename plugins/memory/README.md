# Memory

Staged first-party service for Manager, Bots, agents and other plugins. See
[the adapter contracts](../../crates/hexu-memory-api/src/lib.rs) and
[service layer](src/lib.rs). Existing Manager storage remains unchanged.

```mermaid
flowchart LR
  callers["Manager, bots, agents and plugins"] --> auth["Host identity and namespace ACL"]
  auth --> memory["Memory service"]
  memory --> store["Required store selected per namespace"]
  memory -. optional .-> search["Text, vector or hybrid index"]
  search -. candidate keys .-> memory
  memory --> results["Records reloaded from the authorized store"]
```

- The host binds a verified caller and tenant to each request. Require an
  explicit ACL for read, remember or forget. Support `global` within one
  tenant, `workspace:<id>`, `team:<id>` and `bot:<id>`. Never implicitly
  fall back to global. Treat IDs as opaque data, never filesystem paths.
- Use backend-neutral `~/.hexu/memory/` for local service metadata and local
  engines. Select storage independently from retrieval. A JSON compatibility
  adapter, embedded database or remote plugin may implement Store. SearchIndex
  can use any embedding provider or none. Without an index the store supplies
  recall. Require explicit consent before sending text to external engines.
- One writer owns each scope. The index supplies only keys. Recheck records
  in the authorized store so deleted data stays deleted. An index write error
  after commit requires repair, never blind replay. Keep the adapter bound
  until repair ownership is transferred. Propagate deletion to derived data.
- For migration, wrap Manager's existing MemoryBackend first. Compare reads,
  preserve provenance and revisions, verify scoped exports and switch a single
  namespace under an exclusive lease. Keep the old store available for rollback
  without accepting competing writes. Preserve Manager RPCs during the move.
- The [runnable deployment](../../docs/subsystems/storage.md#runnable-plugin-graph)
  binds a grant policy, memory service and record adapter to a selected
  provider. The host configures one graph per authorization scope. Automatic
  routing by namespace, durable policy storage, index repair and Manager
  cutover remain pending. The current adapter stores key, text and source.
