# DeepSeek Harness design review

[Hexu adapter contract](plugins.md#ui-and-server-adapters) · [History](history.md)

Source review pinned to [361c7c02](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754).
The upstream project describes itself as a [developer preview](https://github.com/deepseek-ai/deepseek-harness).
The review examined the actual Cordis bundle patches, package groups and
service documents. No upstream plugin was installed or executed.

## What ships together

Counts below are top-level insert rows in the referenced patch, excluding
overrides and nested child rows. A declared row can be disabled or conditional.
These counts are neither installed package totals nor runtime plugin counts.

| Layer | Inserts | What to learn |
| --- | ---: | --- |
| [Base](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/base/cordis.patch.yml) | 109 | Service availability drives activation. Separate persistence, projections, search, policy, tools and their UI |
| [Web](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/web-app/cordis.patch.yml) | 124 | Client contributions and server controllers can share one profile while retaining different capabilities |
| [Headless](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/headless/cordis.patch.yml) and [ACP](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/acp-app/cordis.patch.yml) | 2 each | Compose a thin protocol entry point and its startup service. Reserve protocol output for frames |
| [SDK](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/sdk-app/cordis.patch.yml), [preset](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/sdk-preset/cordis.patch.yml), [minimal](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/sdk-minimal/cordis.patch.yml) | 23, 1, 39 | The minimal tree stands alone. A small client can omit most services |

## Translate the useful parts

```mermaid
flowchart TB
  profiles["Reviewed deployment and per-agent profiles"] --> resolver["Resolve versioned providers"]
  resolver --> domain["Session, goal, plan and team services"]
  resolver --> IO["Persistence, attachments and spill"]
  resolver --> model["Model route, tools and budgets"]
  domain & IO --> views["Projections, query and search"]
  views --> context["Compacted context with evidence"]
  model --> context
  views --> apps["Desktop, CLI, mobile and ACP"]
```

| Upstream pattern | Hexu decision |
| --- | --- |
| [Session packages](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/session) and [projection](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/session/session-projection) | Preserve immutable events, register format readers and upcasters, expose projections with their last applied event. The base selects JSONL persistence. SQLite persistence exists separately. A query cache can be disabled even when another SQLite search index is active |
| [Compaction](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/compaction) and [spill](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/spill) | Split token measurement, overflow handling, tool-output trimming, image offload, blob retention and summarization. Expose exact originals through authorized citations |
| [Session export](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/session-query/session-log-export) and web chat import | Offer a portable archive with lineage, subagents and attachments. Make inclusion of independent branches explicit. Keep a human-readable transcript separate |
| [Capability families](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/README.md) | Separate operating service, adapter and model tool. Apply this to filesystem observation, shell, terminal, SSH, LSP, jobs, browser, CUA, subagents, skills and MCP. Bundle compatible filesystem and process providers for one environment |
| Base agent services and web presets | Give each agent a scoped tool catalog, goals, plan, team membership, timeout, repetition guard and optional auxiliary model for title, translation or review. Meter every auxiliary request |
| [Connector directory](https://github.com/deepseek-ai/deepseek-harness/tree/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/connector) and web controls | Reuse account references and settings surfaces across connector packages. Keep channel, tool, trigger and grant bindings independent. Treat package availability separately from profile activation |
| [Web CUA layer](https://github.com/deepseek-ai/deepseek-harness/blob/361c7c02f1cdfd9afb63042cbbdf7f909d127754/packages/bundle/web-app/cua.patch.yml) | Keep UI, provider registry, capture, frame delivery and control claims separately selectable. Pair client support with an explicit remote capability |

Preserve operator pins and explicit leases in Hexu. Keep deployment data
declarative. Never evaluate foreign configuration expressions during discovery.
The existing DSH browser and three-RPC subset remains the compatibility target.
Running a full Cordis server would be a separately reviewed worker adapter.
