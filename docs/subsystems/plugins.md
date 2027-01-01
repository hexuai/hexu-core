# Plugin adapters and WebAssembly

[Architecture](../architecture.md) · [Shared classifier](../../crates/hexu-plugin-api/src/adapters.rs)

Keep bundled first-party plugins in the umbrella checkout under `hexu/plugins`.
The independent `hexu-plugins` repository accepts community pull requests.
Neither a catalog listing nor a declared permission authorizes execution.

```mermaid
flowchart TD
  bundled["Bundled plugins"] --> manifest["Reconcile Hexu and Paseo manifests"]
  community["Community submission or external repo"] --> manifest
  manifest --> roles["Discover client and server roles"]
  roles --> wasm["WASM ABI v1"]
  wasm --> ui["Desktop Wasmi guest"]
  wasm --> server["Server guest on compatible host"]
  roles --> scripts["Hexu, legacy TPUI, Paseo or DSH"]
  scripts --> compiler["UI adapters and Porffor AOT"]
  roles --> ts["TypeScript server entry"]
  ts --> bridge["Optional headless Manager bridge"]
  ui --> render["Native UI tree and events"]
  compiler --> render
  bridge --> policy["Scoped actions, RPC and events"]
  server --> policy
  ts --> policy
```

## Discovery versus execution

Inspect both `hexu-plugin.json` and `paseo-plugin.json`. Reject conflicting
manifests. The installer owns safe file discovery, ID validation, legacy
mapping, revision pinning and installation. The core classifier consumes
already validated metadata and a relative file inventory. It does not read
guest bytes, execute build commands, verify compatibility or load code.

| Role | Selection and existing implementation |
| --- | --- |
| WASM UI | A WASM declaration takes precedence in the desktop loader. ABI 1 with `wasm.ui` selects a screen module. A server-only declaration suppresses script UI fallback |
| WASM server | `wasm.server` selects the server guest. A module may provide both roles. Check runtime availability independently for each role |
| Hexu | `index.hexu.tsx` or `.ts` with the Hexu SDK |
| Legacy TPUI | CLI maps `index.tpui.tsx` or `.ts` to the Hexu entry during installation |
| Paseo | `index.client.tsx`, `.ts`, `.jsx` or `.js` with the React Native adapter |
| DSH | Browser half via `dsh.client` and a local package export for `./client`. A compatible daemon supplies server actions |
| Server scripts | CLI detects `index.server.ts` or `.tsx`. The desktop Manager bridge requires `index.server.ts` and a visible RPC action when no UI entry wins |

Client SDK adapters live under `hexu-server/scripts/plugin-host`. The
desktop host chooses entries in `hexu-ui/src/plugin_aot.rs`. Keep UI runtime,
server runtime and Manager action support distinct. The current CLI discovery
in `hexu-cli/src/plugins/discover.rs` classifies script entries and does not
report WASM roles. The shared classifier intentionally represents those roles.

## Guest boundaries

Keep `hexu_input_v1` and `hexu_eval_v1` with the existing import-free guest
contract. Separate UI event generations, render trees and effects from server
RPC, tool requests, persistent settings and optional `hexu_server_shutdown`.
The host enforces ABI version, memory and fuel limits, output shape, deadlines
and grants. A UI-only guest gets no implicit access to agent lists, workspace
contents or other plugins. Never fall through to native code after a rejected
WASM declaration. Keep native sidecars and compiled libraries explicit.

The server checkout includes `src/wasm.rs` and a packaging test expecting
`packages/server/src/server/plugins/wasm-native.ts`. That bridge is absent in
the inspected hexu-paseo checkout at a6f715b5b. Require a compatible release
pair and an end-to-end smoke test before advertising native server WASM.
WASM plugin guests and compiling Hexu itself for the web are separate concerns.

## Compatibility gate

Run `cargo test -p hexu-plugin-api --test examples -- --ignored` with the
umbrella checkout present. It checks 14 example packages without executing
them. Before replacing either loader, compare real discovery, build, load,
settings, event replay, action authorization, errors, upgrade and unload in
isolation. Keep the original loader selectable until parity passes.

## Dependency-aware lifecycle

Adopt service composition from [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness)
and scoped disposal from [Cordis](https://www.npmjs.com/package/@cordisjs/core).
Use a single plugin contract for built-ins and add-ons. The minimal bootstrap
owns graph resolution, policy enforcement, lifetime tracking and recovery.
Bundled, pinned and privileged are independent properties. The operator owns
pins. Plugins cannot self-grant privileges or remove a host pin.

```mermaid
flowchart TD
  profile["Deployment profile"] -->|pins| policy["Admission service"]
  manager["Manager instance"] -->|requires| memory["Memory service v1"]
  bot["Bot with memory enabled"] -->|requires| memory
  memory -->|requires| store["Selected store instance"]
  memory -. optional .-> vector["Search index"]
  agent["Live agent process"] -->|lease| runner["Runner adapter"]
```

Resolve versioned service requirements to scoped provider instances before
activation. Reject missing or ambiguous providers and required cycles. Start
providers first. Remove dependent registrations before disposing providers.
Optional consumers must handle absence. A profile may promote an optional
dependency to required, for example a bot that mandates semantic retrieval.

The [unload check](../../crates/hexu-plugin-api/src/lifecycle.rs) reports
pins, active dependents and live resource leases. Show the reasons in UI
and CLI. For example, disabling the memory store requires switching the memory
service to another store or disabling its consumers first. A bot with no
memory configured adds no such edge. A pending write or active PTY can still
block disposal after consumers detach.

For actual unload, lock graph changes, stop new leases, drain current work,
recheck blockers and remove registrations atomically. Reject unknown instances.
No implicit cascade or force unload. A replacement must satisfy the same
contract and pass health and state checks before an exclusive handoff. Keep
the old provider on failed staging. If a required provider crashes, suspend
dependent operations until recovery. Disabling a plugin in the next boot
profile is separate from unloading a live instance.

Expose typed settings with live, restart-required and deployment-only fields.
Dispose registered tools, timers, UI slots and subscriptions with the owning
instance. Use the same lifecycle at the host boundary for Rust, Wasm and
sidecars. Actual unload may require restarting a process. This design does
not embed the Cordis runtime or add DSH server compatibility.

## Registry lifecycle

The [Rust registry](../../crates/hexu-plugin-api/src/registry.rs) now resolves
a deployment before startup. The host supplies one trusted deployment per
isolation scope. Its instance IDs are local to that registry. Two instances
of the same plugin can have different dependencies. The host derives these
from the capabilities enabled for each instance.

```mermaid
stateDiagram-v2
    [*] --> Planning
    Planning --> Rejected: invalid, missing, ambiguous or cyclic
    Planning --> Mounting: providers first
    Mounting --> Rollback: factory error
    Rollback --> [*]: drop mounted handles in reverse
    Mounting --> Active: all handles ready
    Active --> Active: unload blocked by pin or dependent
    Active --> Draining: stop new work
    Draining --> Draining: existing lease still held
    Draining --> Active: cancel drain
    Draining --> Unloaded: release last lease and unload
    Active --> Unloaded: direct unload with no blockers
    Unloaded --> [*]
```

Inspect the [example deployment](../../fixtures/deployment.json) without
executing plugin code.

```sh
cargo run --locked -p hexu-plugin-api --example plan -- fixtures/deployment.json
```

- A service matches an exact positive API version. Select a provider by
  instance ID when several provide the same service. An optional service can
  be absent. Ambiguity still requires a choice.
- The mount callback receives required providers only. Optional services
  are resolved through `Registry::service` after activation. Hold a provider
  lease for the duration of background work. Dropping the last lease clone
  releases the blocker. Draining removes the instance from new lookups.
- The example's assistant and Manager require memory. Triage only requires
  authorization. Unload both memory consumers before memory itself. The
  optional search plugin may drain independently. Only deployment policy pins
  the authorization service.
- Give the registry owning handles whose destructors undo registrations.
  Startup failure drops earlier handles in reverse order. Explicit unload
  rechecks blockers while holding exclusive access. Host shutdown must drain
  outstanding work before dropping the registry. This is a synchronous host
  primitive. Dynamic library unloading, async teardown, restart supervision
  and live deployment replacement remain host responsibilities.

The design draws on [Cordis service resolution](https://github.com/cordiverse/cordis/blob/main/packages/core/src/reflect.ts)
and [task and effect cleanup](https://github.com/cordiverse/cordis/blob/main/packages/core/src/fiber.ts).
Hexu validates the graph up front and reports blocked unloads to the operator.

## UI and server adapters

**Recommendation.** Select the package adapter, runtime and placement
independently. Put compatibility at the SDK and RPC boundary. Keep WASM
optional underneath an adapter if a tested compiler and guest ABI exist.
An existing JavaScript package expects runtime APIs, React components or
server hooks. The Hexu WASM ABI alone supplies none of those.

```mermaid
flowchart TB
  package["Validated package and pinned revision"] --> discover["Discover UI and server entries separately"]
  discover --> ui["Client registry"]
  discover --> server["Server registry"]
  subgraph Client["Client process and optional worker"]
    ui --> h["Hexu or mapped TPUI"]
    ui --> p["Paseo React Native subset"]
    ui --> d["DSH browser subset"]
    ui --> w["Hexu WASM UI v1"]
    h & p & d --> js["Script or packaged AOT adapter"]
    w --> wasm["Bounded Wasmi UI instance"]
    js & wasm --> tree["Native render tree, slots and events"]
  end
  tree -->|scoped RPC| gate["Server action broker"]
  server --> gate
  subgraph Host["Server host and supervised guests"]
    gate --> native["Trusted Rust service"]
    gate --> ts["Paseo TypeScript adapter"]
    gate --> v1["Hexu WASM server v1 adapter"]
    ts --> worker["Compatible script worker"]
    v1 --> guest["Isolated Wasmi process"]
    worker & guest & native --> check["Validate results and proposed effects"]
  end
  check --> effects["Host-owned settings, events, tools and storage"]
```

The [guest bindings](../../crates/hexu-plugin-api/src/guest.rs) turn an
approved role into a required v1 adapter dependency. Each host instantiates
only its side. Use a stable installation ID plus role and scope as the guest
instance ID. Select a provider when several implementations are available.
If an adapter is unavailable, leave that role disabled and report the missing
service. Start an independent role only if its declared dependencies resolve.
A required cross-host RPC needs a local proxy with a verified remote handshake.
Losing the proxy disables dependent actions.

| Guest | Local adapter service | Compatibility target |
| --- | --- | --- |
| Hexu UI and legacy entry | `adapter.ui.hexu` or `adapter.ui.tpui` | Hexu SDK and explicit legacy mapping |
| Paseo UI | `adapter.ui.paseo` | Supported React Native views, hooks, slots and effects |
| DSH UI | `adapter.ui.dsh` | Browser module loader, supported React and CSS subset, three plugin RPCs |
| Headless actions | `adapter.ui.manager` | Visible Manager RPC declarations |
| Hexu UI guest | `adapter.ui.wasm-v1` | Import-free UI ABI, bounded evaluation and native rendering |
| Compatible server script | `adapter.server.paseo` | Paseo server SDK, contribution hooks, handlers and disposal, including DSH shims |
| Hexu server guest | `adapter.server.wasm-v1` | Import-free server ABI, host-owned settings and validated requests |

An ordinary Paseo backend can keep hosting its own plugins. Bind a proxy to
that owner instead of launching a second copy. Future native Hexu deployments
can supply a compatible worker behind the same adapter service. Preserve
plugin ID, state directory, action names, caller context, error shapes,
event ordering and unsubscribe semantics. Reject unsupported hooks or version
ranges during planning. Upstream compatibility needs package-level tests.

## Server dispatch and DSH bridge

```mermaid
sequenceDiagram
    participant U as UI adapter or headless caller
    participant H as Server broker
    participant A as Selected server adapter
    participant W as Isolated guest or existing daemon
    participant S as Granted host service
    U->>H: Plugin ID, operation, payload and request ID
    H->>H: Bind caller, origin and revision, check grant and schema
    alt Missing role, method or grant
        H-->>U: Explicit unavailable or denied result
    else Allowed
        H->>A: Acquire lease and invoke with deadline
        A->>W: Translate request into SDK or guest ABI
        W-->>A: Result or proposed effect
        A->>H: Validate shape, generation and limits
        opt External mutation requested
            H->>H: Require approval bound to exact action and recheck
            H->>S: Commit once under scoped operation ID
            S-->>H: Durable receipt
        end
        H-->>U: Return result or pending status and release lease
    end
```

| DSH bridge call | Wire input | Required server behavior |
| --- | --- | --- |
| `dsh.fetch` | `{url, method, body}` | Route inside the bound plugin. Check exact method, allowed relative route and body. Return status and JSON. No general network proxy |
| `dsh.settings.read` | `{id}` | Host supplies the bound package ID. Read scoped values and revision |
| `dsh.settings.mutate` | `{id, ops}` | Check write grant and allowed paths, validate the operations and return the updated revision |

The [DSH example](https://github.com/hexuai/hexu/tree/main/examples/plugins/dsh-notes)
uses a Paseo `index.server.ts` shim. A future WASM or Rust handler can
implement the same calls if it advertises them. Support each method
independently. A UI-only package can still render offline content. Reject
an unavailable route with a visible error. Running an arbitrary DSH host
plugin or assuming a Node API exists inside WASM is out of scope.

Use process isolation and OS restrictions for untrusted code. Loading a
compiled native library gives it host privileges. Restrict in-process AOT
to explicitly trusted builds. A separate PID alone cannot enforce grants.
Deny ambient filesystem, network and secrets to restricted workers. Use
host RPC for effects. Legacy code with unrestricted access needs explicit
trust and cannot claim the same enforcement. Drain work, unsubscribe,
invoke bounded shutdown, then release the adapter. Reject stale replies
from prior generations.

**Implemented here** are metadata discovery, required adapter bindings,
typed host services, disposable guest handles, DSH request encoding and
tests with an echo adapter. The registry checks service names and versions
at mount and Rust types at lookup. `Catalog` is for trusted native factories.
It provides no guest sandbox. Compiler integration, guest execution,
transport, grant enforcement for guest messages and release compatibility
remain host work. Existing loader paths above are evidence for migration.
