# Connections and relay ownership

Part of the [Hexu architecture](../architecture.md). Keep existing Paseo
pairing and local SSH access working throughout migration. Hexu relay and
automatic route selection are proposals. No new listener or relay is enabled
by this design.

## Connection paths

The diagram shows the target topology. Today the managed gateway forwards loopback TCP and supervises the backend. The Paseo worker maintains the paired relay connection. Core defines contracts and does not open either listener.

```mermaid
flowchart TB
  client["Hexu desktop, CLI or mobile"] --> select["Configured host and allowed routes"]
  select --> local["Same host: IPC or loopback"]
  select --> lan["Direct LAN or authenticated TLS"]
  select --> tail["Tailscale address or MagicDNS"]
  select --> ssh["Local OpenSSH client"]
  tail --> ssh
  ssh --> forward["Loopback-only local port forward"]
  forward --> remote["Remote loopback listener"]
  remote --> gateway["hexu-server"]
  local --> gateway
  lan --> gateway
  tail --> gateway
  select --> hexrelay["Hexu relay"]
  hexrelay --> connector["Outbound gateway connector"]
  connector --> gateway
  gateway --> router["Authorized backend routing"]
  router --> native["Native Hexu or other adapters"]
  router --> paseo["Paseo daemon"]
  select --> direct["Explicit direct adapter"]
  direct --> external["External daemon"]
  stock["Stock Paseo client"] --> legacy["relay.paseo.sh"]
  select --> legacy
  legacy --> owner["Single Paseo relay owner"]
  owner --> paseo
  stock --> paseo
```

| Route | Use | Boundary |
| --- | --- | --- |
| Local | Same machine | Existing loopback endpoint or supported private IPC. Keep owner-only endpoints separate |
| Local SSH forwarding | Reach a remote daemon through the user's local SSH client | Preserve `hexu ssh`, SSH aliases, credentials, host verification and ProxyJump. Forward a local loopback port to the remote loopback listener |
| LAN or hosted | Direct connection to a configured host | Use the endpoint's authenticated protocol. Public hosted connections use TLS |
| Tailscale | Reach a host by tailnet address or MagicDNS name | Use an explicitly configured tailnet listener or SSH over the tailnet. Keep Hexu admission in place |
| Paseo relay | Existing paired Paseo devices | Preserve the existing pairing and protected wire protocol |
| Hexu relay | Proposed remote path to a managed Hexu gateway | Separate enrollment, route ownership and end-to-end session between device and gateway |

Tailscale supplies reachability. It is independent of the backend, codec and
device identity. A loopback-only daemon remains reachable through SSH without
opening a tailnet listener. Running local OpenSSH over Tailscale does not
require adopting Tailscale SSH. A terminal opened inside a session is a
separate workload from the SSH tunnel carrying the connection.

## Preserve Paseo pairing

Today hexu-server forwards bytes on its managed listener. Hexu-Paseo owns the
existing end-to-end session, pairing and relay connection. Keep `hexu pair`
and `relay.paseo.sh` scoped to Paseo. Keep the original `server-id`,
`daemon-keypair.json`, route settings and device grants in the existing home.
Stock clients must still connect directly or through the existing relay.

**One control connection owns each Paseo relay route.** A second connection
can displace the first. Starting the native backend or enabling Hexu relay must
leave that ownership alone. Do not proxy an already paired route through an
additional terminating endpoint.

If admission moves to the gateway later, verify stock-client compatibility
before cutover. Coordinate exclusive ownership, stop the prior connector,
confirm release and then start the replacement. On failed health checks,
relinquish the replacement before restoring the previous owner. Halt if
ownership is uncertain. Preserve pairing across the switch.

## Proposed Hexu relay

```mermaid
sequenceDiagram
  participant D as Paired device
  participant R as Hexu relay
  participant G as Hexu gateway
  participant B as Selected backend
  G->>R: Establish outbound route
  D->>R: Request enrolled gateway route
  R-->>G: Forward connection request
  D->>G: Authenticate end-to-end through relay
  G->>G: Check device and operation grants
  G->>B: Dispatch authorized operation
  B-->>G: Result or event
  G-->>D: Protected response through relay
```

The proposed relay forwards protected streams. Keep backend credentials,
session contents and admission decisions at the endpoints. The terminating
gateway can read traffic and must enforce device, backend and operation grants.
Use separate Hexu enrollment and route identifiers. Do not repurpose Paseo
pairing codes. Support revocation, bounded queues and reconnects. Define relay
metadata retention, quotas and protocol compatibility before deployment.
Hosting, naming and the final relay protocol remain open.

## Selection and recovery

1. Store the stable host identity separately from route candidates. Respect
   pinned routes, including SSH-only and existing Paseo pairings.
2. For a new managed Hexu profile, prefer same-host IPC, then configured
   direct LAN or Tailscale, then configured SSH and finally an explicitly
   enabled Hexu relay. This order is a proposed default. A pinned route wins.
3. Retry another allowed path only on reachability failures. Stop on identity
   mismatch, denied admission, revoked grants or failed host verification.
   Never silently switch backend, tenant or pairing authority.
4. On reconnect, verify the same host and backend, renegotiate capabilities,
   replace the connection token and resume from acknowledged cursors.
   Refresh snapshots on gaps. Do not replay unacknowledged input or mutations
   without a deduplication guarantee.
5. Close tunnels created by the client when no longer needed. Preserve
   user-managed tunnels and detached workloads. Mobile clients need their own
   supported tunnel integration before offering SSH.

## Compatibility checks

| Scenario | Required result |
| --- | --- |
| Existing paired stock phone and Hexu desktop | Direct and Paseo relay connections retain identity, sessions, grants, notifications and plugin discovery |
| Start Hexu relay alongside Paseo | Existing control connection remains active, with no re-pairing |
| Restart or roll back gateway | Exactly one owner per relay route, no duplicated input or missed snapshot recovery |
| SSH alias, ProxyJump and local port collision | Respect local SSH configuration, report failures and keep forwarding loopback-only |
| Tailscale direct and SSH over Tailscale | Resolve the same expected host, without exposing a public listener |
| Tailnet loss with a pinned route | Stay disconnected until the permitted route returns |
| Device revoked during streaming | Stop delivery and prevent automatic route fallback |
| Two backends use the same native session ID | Keep resources, subscriptions and replies isolated |
| Computer Use over a restricted link | Prefer negotiated direct media when available and retain authorized binary VNC fallback |

These are acceptance criteria. The core loopback and codec tests cover only
part of this matrix. See the umbrella [architecture](https://github.com/hexuai/hexu/blob/main/docs/architecture.md)
and [adapter research](https://github.com/hexuai/hexu/blob/main/docs/research/daemon-adapters.md)
for existing behavior and transition constraints.
