# Computer Use and remote desktop

[System architecture](../architecture.md) · [Connection paths](connectivity.md) · [Session migration](execution.md)

A desktop can be opened in a **Desktop tab** without an agent. An authorized
agent can also use a desktop while the tab is closed. To watch an agent, attach
a viewer to the same desktop ID. Creating another viewer must not create
another machine, agent or desktop.

## Current baseline

The existing hexu-ui Desktop view includes local shared-memory and binary VNC
paths and an optional embedded TailRemote viewer. The cua-driver plugin supports
opt-in host control and private container desktops shared by workspace or
allocated per agent. Its **Take control** and **Hand back** actions pause and
resume agent access. Web and mobile takeover currently provide pause only.

The plugin pauses input during pending approvals and blocking questions. Its
current private-desktop pause is broad because multiple agents can share a
desktop. Independent question queues and existing local-driver MCP connections
are outside that pause. Verify those paths separately before promising exclusive
control. Native WebRTC, uniform provider support and the controls below are
design targets.

## One desktop, multiple clients

```mermaid
flowchart TB
  tab["hexu-ui Desktop tab"] --> view["View subscription"]
  mobile["Authorized remote viewer"] --> view
  tab --> human["Human input"]
  agent["Agent"] --> tools["CUA tools: inspect, click, type"]
  tools --> observe["Authorized observations"]
  tools --> control["Desktop control arbiter"]
  human --> control
  grants["Device grants, approvals and takeover"] --> control
  view --> media["Capture and media negotiation"]
  media --> desktop["Desktop session ID"]
  observe --> desktop
  control --> desktop
  desktop --> host["Opt-in host display"]
  desktop --> private["Private container or VM display"]
  desktop --> remote["Remote host or virtual display"]
  desktop --> provider["Provider-managed desktop if exposed"]
```

Keep a desktop descriptor scoped by origin, execution ID, desktop ID and
generation. Include the display, geometry, sharing scope and supported actions.
Bind an agent or workspace only when applicable. A PTY carries terminal I/O.
A desktop carries pixels and input. Both can belong to the same environment.

| User action | Target behavior |
| --- | --- |
| Open Desktop | Select a host, workspace or provider display and start view-only |
| Watch agent | Open its existing desktop in a tab beside conversation, editor or terminal |
| Give agent access | Select an explicit desktop, grant scoped CUA access and show who controls it |
| Take control | Pause agent input, wait for confirmation, then enable human input |
| Hand back | Release pressed keys and buttons, recheck grants and pending approvals, then explicitly resume |
| Close tab | Stop the viewer stream and release manual input. Keep the environment alive according to its own lifetime policy |
| Disconnect | Drop input ownership, discard queued input and require fresh authorization to regain control |

The tab should show host, execution environment, display, active controller,
connection state and transport. Expose view-only, take control, hand back,
pause, stop and disconnect separately. Opening a tab, focusing it or reconnecting
must never silently grant control. A private desktop failure must not redirect
input to the user's physical display.

## Input ownership

```mermaid
sequenceDiagram
  participant A as Agent
  participant D as Desktop controller
  participant U as Desktop tab
  U->>D: Attach view-only
  D-->>U: Stream frames and controller status
  A->>D: Authorized action for current generation
  U->>D: Request takeover
  D->>D: Pause agent writers and invalidate queued actions
  D-->>U: Confirm exclusive human input
  A->>D: Attempt action during takeover
  D-->>A: Paused
  U->>D: Hand back and release held keys
  D->>D: Recheck grants, pending questions and display identity
  alt Agent may resume
    D-->>A: Issue fresh control generation
  else Approval or access required
    D-->>U: Remain paused
  end
```

Arbitrate per desktop, including all agents sharing the display. Enforce
ownership at the input endpoint. Treat view, agent observation, pointer and
keyboard input, clipboard, file transfer and recording as separate permissions.
Reject stale input after resize, display change or reconnect. Never buffer
actions for later replay. If a provider cannot confirm exclusive takeover,
offer observation only or its clearly labeled external control flow.

## Media is independent of session routing

```mermaid
flowchart TD
  select["Authorized desktop attachment"] --> local{"Same machine and supported shared buffer?"}
  local -->|Yes| shm["Local shared memory or DMA-BUF"]
  local -->|No| hosted{"Provider controls the viewer?"}
  hosted -->|Yes| api["Provider stream or approved external viewer"]
  hosted -->|No| rtc{"Direct media negotiated?"}
  rtc -->|Yes| stream["TailRemote or planned native WebRTC"]
  rtc -->|No| fallback{"Authorized daemon stream available?"}
  fallback -->|Yes| vnc["Binary VNC over existing session"]
  fallback -->|No| unavailable["Report unavailable and preserve session"]
```

Prefer direct media on reachable LAN or Tailscale paths when authorized.
Over SSH, relay or TCP-only links, retain the existing protected daemon stream
where supported. A relay connection alone does not imply WebRTC support.
Native WebRTC belongs in the capture driver, with platform capture, hardware
encoding where available and negotiated codecs. Keep the UI renderer separate
from the provider or capture driver. Avoid exposing raw viewer URLs in logs.

## Migration and tests

Before moving a session, inventory displays and active control. Pause input,
release held keys, invalidate the old generation and detach viewers. A compatible
VM checkpoint may preserve desktop applications. Otherwise reconnect to an
explicitly retained remote display or create a fresh desktop on the target.
Show which windows and files will be lost. Return viewers in read-only mode.
Never copy desktop access tokens or silently resume an agent on a new display.

Verify two viewers and one controller, two agents sharing a workspace, agent
operation with no viewer, simultaneous takeover requests, approval during
takeover, revoked grants, media fallback, tab closure, controller disconnect,
display resize, absent provider controls and a migration interrupted mid-handoff.
