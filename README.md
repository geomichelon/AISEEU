<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first AI and software engineering intelligence" width="100%">
</p>

# AISeeU Community

**One place to understand your AI applications.**

Connect your existing AI and observability tools. Inspect model usage, costs,
latency, errors, retries and code-linked evidence in a local dashboard or your
coding agent. Built in Rust, open source under Apache-2.0.

> **Current experimental source-build channel: alpha.5** — [Homebrew formula](https://github.com/geomichelon/homebrew-tap/blob/main/Formula/aiseeu-alpha.rb), for macOS 15+ Apple Silicon. This is a local source compilation, not an attested or notarized alpha.5 binary. The alpha.6 integration candidate is available only in development.

> **Separate public experimental alpha.2 binary channel** — [GitHub release](https://github.com/geomichelon/AISEEU/releases/tag/v0.1.0-alpha.2) and [Homebrew tap](https://github.com/geomichelon/homebrew-tap) are published. Native distribution and provenance CI passed, including installation from the public release URL. Live provider authorization, authenticated agent sessions, a staging pilot and a clean end-user Mac check remain pending. Not production-ready.

## Install AISeeU

For the tutorials below, choose the experimental **alpha.5 source formula**. The Cask remains an older, separate channel.

### Experimental source formula

The separate keg-only experimental source-build formula is available from the tap.
It compiles locally with developer tools; it is not a signed/notarized prebuilt artifact.

```sh
brew update
brew install --formula geomichelon/tap/aiseeu-alpha
# If already installed: brew upgrade --formula geomichelon/tap/aiseeu-alpha
export PATH="$(brew --prefix geomichelon/tap/aiseeu-alpha)/bin:$PATH"
aiseeu --version
```

The alpha.2 Cask remains unchanged. Confirm the executable version before use.

### Binary-only alpha.2 Cask

On macOS 15+ with Apple Silicon and Homebrew:

```sh
brew install --cask geomichelon/tap/aiseeu
aiseeu --version
aiseeu demo
```

If you previously added the tap before the formula was published, run `brew update` first.
For future updates: `brew update && brew upgrade --cask geomichelon/tap/aiseeu`.

The Cask installs the precompiled CLI without a source build or an Xcode dependency for AISeeU installation. No Rust, Python, SQL or model API key is required. Git is required for project initialization.

[Cask CI](https://github.com/geomichelon/homebrew-tap/actions/runs/50696640108) verified provenance, installation, version, demo, examples and uninstall on macOS ARM64. A clean Mac without current Xcode remains to be tested. The alpha.2 archive is not Apple Developer ID notarized. Alpha.3 is under development; the maintainer-only [Apple signing and notarization procedure](docs/development/APPLE_NOTARIZATION.md) describes the planned signed distribution. Do not disable Gatekeeper.

If the formula is already installed, uninstall it first with `brew uninstall --formula geomichelon/tap/aiseeu`. Do not install both packages at once. The formula remains an alternative for hosts with compatible developer tools; project data is not removed.

For Linux x86-64 (Ubuntu 22.04 tested), or to download the macOS executable directly, see the
[release assets and checksums](https://github.com/geomichelon/AISEEU/releases/tag/v0.1.0-alpha.2).
The artifacts include licensing, dependency notices and SBOM evidence; verify checksums and
[provenance](docs/development/PROVENANCE.md) before using direct downloads.

Alpha.3 development adds a native Replicate connector for an explicitly selected
set of predictions. It is not available in the alpha.2 release. See
[the developer preview](docs/development/NATIVE_REPLICATE.md) for its scope.

Alpha.3 development also introduces the [Universal Connector Engine](docs/development/UNIVERSAL_CONNECTOR.md), declarative API mapping, offline previews, multimodal evidence, a read-only Connector Hub and incremental discovery. These are not available in the published alpha.2 package.

### Alpha.7 development candidate

[Extended model discovery](docs/development/EXTENDED_MODEL_DISCOVERY.md)
reads a bounded set of committed JSON and YAML declarations. It reports static
gateway candidates, uncertainty and explicit modality separately from code,
saved activity and catalog evidence. A private, revision-pinned map can assert
custom identities without exporting their names. The dashboard and configured
MCP can read a prepared configuration table. Try the
[offline tutorial](docs/alpha7/tutorial.md) using the development build.

### Alpha.6 development candidate

The combined development build supports three offline workflows.
[Try them in a disposable workspace](#tutorial-13-alpha6-development-previews).

- [Connector lifecycle](docs/development/CONNECTOR_LIFECYCLE.md) lets authorized
  users enable, disable and reconfigure compatible connectors while preserving
  history. Sync requires separate approval.
- [Discovery checkpoints](docs/development/INCREMENTAL_DISCOVERY_CHECKPOINTS.md)
  add opt-in `discover --checkpoint` reuse and explicit `discover --write-checkpoint`
  persistence to the bounded committed-tree scanner.
- [Quality gates](docs/development/QUALITY_GATES.md) compare owner-reviewed
  equivalent local evaluation workloads with `aiseeu eval gate`. The policy
  distinguishes pass, fail, insufficient evidence and invalid input.

### Alpha.5 development — Model intelligence

In a revision-pinned initialized project, the development command
`aiseeu models correlate` returns JSON evidence for exact provider/model identity
matches between committed references and saved activity groups. Optional
`--catalog FILE` accepts a bounded user-supplied snapshot. Neither a match nor
catalog membership proves callsite execution, current availability or cost attribution.
See [the model intelligence contract](docs/development/MODEL_INTELLIGENCE.md).
The development CLI also supports explicit credential-visible listing from
OpenAI, Anthropic and the Gemini Developer API, plus Replicate's public catalog:
`aiseeu models catalog PROVIDER --yes`. Use
`aiseeu models correlate --provider PROVIDER --yes` to compare listed models
with committed references in memory. It does not make inference requests and
never treats listing as proof of entitlement or earlier usage.
The committed scanner also discovers selected model environment-reference
syntax in Go, Python and JavaScript/TypeScript. Use
`aiseeu models correlate --bindings FILE` with a reviewed, revision-scoped
model-only mapping to correlate these references without reading environment
values or secrets. Unmapped references remain unresolved.
A new `aiseeu report callsites` candidate inventories multiple explicit markers
in reviewed committed files, correlates same-revision saved runtime evidence,
and reports per-location latency, errors, retries and optional estimated costs.
Unmatched and ambiguous telemetry remains a separate unattributed aggregate.
The candidate `aiseeu report recommendations` uses the same read-only input
and returns deterministic, evidence-linked review candidates for retries,
failures, latency tails and model-cost benchmarks, not automatic fixes or
verified savings. Small samples and missing evidence remain visible.
The read-only `aiseeu report validate-recommendation` candidate binds a reviewed
recommendation to a matched owner-reviewed benchmark projection, compares
quality, errors, retries, latency and estimated cost, and refuses to treat
incomplete or nonfresh evidence as a validated improvement.
Prepare an opt-in private snapshot with `aiseeu intelligence prepare --file REL --apply`.
The configured MCP and live dashboard expose four paginated intelligence views
without network access or arbitrary path arguments. See [unified MCP](docs/development/UNIFIED_MCP.md).
See [source cost inventory](docs/development/MULTILINGUAL_SOURCE_COST.md).
Alpha.5 is available in the experimental source-formula channel. Check the [tap](https://github.com/geomichelon/homebrew-tap) for the currently approved revision and version. No prebuilt alpha.5 release is authorized by this source-channel update.

### Alpha.4 development — Connector Hub and AI Model Registry

The development branch introduces an interactive, **offline local dashboard**:
run `aiseeu dashboard` in an initialized project, search connectors and
observed model groups, and select sources to prepare a terminal connection plan.
The new **Add connector** form creates and exports a declarative manifest from
the same Rust templates used by the CLI and MCP. No browser credentials,
automatic network requests or hidden shell execution.

The current development slice exports a draft; use the existing Rust
`aiseeu connector validate FILE`, `aiseeu connector preview FILE SAMPLE`,
and explicit `aiseeu connector install FILE --apply` to validate and install.
Claude Code and Codex can assist through the existing Connector Builder tools and
the new paginated `get_model_registry` MCP tool. The registry lists **observed**
named models with original source/window and metric meanings; no global model
availability catalog or cross-source cost totals are inferred.

The opt-in live workspace (`aiseeu dashboard --live`) now supports native non-secret settings, local credential checks, custom manifest validation/installation, redacted sample previews and explicitly authorized sync for supported sources. Google billing sync remains terminal-only, and API keys stay in environment or the opted-in macOS Keychain. Live provider-catalog discovery is introduced separately in alpha.5. See [Alpha.4 Connector Hub](docs/development/CONNECTOR_HUB.md).
The published Homebrew version remains separate from the development version.

The live workspace automatically scans committed dependency manifests and shows
**Detected integrations** and suggested connector setup alongside actual saved
connector state. The scan never activates a source or infers credentials, usage,
or available model IDs. It can be partial; eligible manifests and failures are
shown separately. Gemini detection does not imply a Google Cloud billing connector.

The AI Model Registry now separates **Detected in committed code** from
**Observed in telemetry**. The static scanner recognizes reviewed model-ID
literals in simple model assignments across Go, Python, JavaScript/TypeScript,
Rust, Java, Swift and C#, and explicit Go string-to-string model alias maps.
Alias keys and unknown values are never emitted. It returns model, provider hint, file, line, language
and committed revision, with explicit coverage limits (up to 256 files of 64 KiB\n each and 512 references overall; likely production model paths first). It never resolves
environment variables, emits arbitrary strings, claims availability or counts
static references as requests. View the same evidence using
`aiseeu discover --format json` (field `model_discovery`).

Local dashboard sessions can be restricted at launch:

```sh
aiseeu dashboard --live --role viewer
aiseeu dashboard --live --role developer
```

The four supported local roles are owner (default), admin, developer and viewer.
Server-side permissions deny disallowed API operations even if a browser is
modified. These are **local session capabilities, not individual user accounts or
full team RBAC**: the process owner can start another process with another role.
Authenticated team membership, project-level identity, revocation and audit are
separate milestones for remote/shared execution. Do not expose the loopback server remotely.

### Local project members (alpha.4 development)

```sh
aiseeu dashboard --live --team
```

The machine owner receives a private owner link and can issue, rotate or revoke
individual project-member credentials from the Team panel, and change each
member's role. Admin can list members and inspect the operation audit; only
Owner can change membership. Member credentials expire after 24 hours and
are persisted only as SHA-256 digests of random 256-bit tokens in the private
`.aiseeu/team.sqlite`. Each request resolves current membership and role.
The audit records actor, role, action, outcome, revision and membership target
without request payloads or tokens. Membership, revocation and audit survive
process restart; the owner session is ephemeral.

This is a local project credential mechanism, not remote team hosting,
password login, verified human identity or SSO. The OS owner remains trusted
and can use the standalone CLI/MCP or recover the local workspace. The live
team listener stays on loopback, and only one team server may hold the workspace
lock. A team-enabled workspace requires the team dashboard mode.

## Try two example projects — no scripts or downloads required

Install AISeeU once. In Terminal, from a folder outside existing Git projects:

```sh
aiseeu examples
aiseeu example run northstar-helpdesk
cd northstar-helpdesk
aiseeu dashboard
```

Or choose `northstar-cloud-metrics` instead. The native Rust CLI creates an
independent Git project, initializes AISeeU, loads fictional evidence and
generates the dashboard. It does not execute application code, download any
files, use credentials or contact providers. Git is required; Bash, Python,
SQL, Go and Node.js are not. Existing projects are never overwritten.

| Project | What you can test | Optional ZIP |
| --- | --- | --- |
| **Northstar Helpdesk** | Go code discovery, retries, timeout evidence, estimated costs, reports, dashboard and MCP | [Download ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) · [File page](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip) |
| **Northstar Cloud Metrics** | Connector Builder, Cloudflare reference, model-level costs/metrics, dashboard and MCP | [Download ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [File page](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip) |

To use a ZIP instead, extract into a fresh folder outside existing Git projects,
open Terminal inside it and run:

```sh
aiseeu example run northstar-helpdesk --here
aiseeu dashboard
```

Use `northstar-cloud-metrics` for the second ZIP. The extracted files must match
the installed build; if they do not, use a matching ZIP or the embedded example.
If the direct download is blocked, open the GitHub file page and click **Download raw file**.
The evidence is entirely synthetic and provider sync is blocked during the lab.

## Use AISeeU with your own project

From a new or existing Git project with a committed baseline:

```sh
aiseeu discover
aiseeu init
aiseeu connect
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

Choose the integrations you want in the menu. The AISeeU installation is shared
across projects, while each project has its own local configuration and evidence.
`connect` does not contact the provider. `sync` uses the authorized credentials you
provide and may incur provider-side API or query charges. Google billing sync has
an explicit query approval and byte cap. Sources can overlap: AISeeU keeps the
estimates and reported charges separate.

### Test individual capabilities

| Capability | Command |
| --- | --- |
| List example projects | `aiseeu examples` |
| Initialize a runnable offline example | `aiseeu example run northstar-helpdesk` |
| Built-in offline cost/retry demo | `aiseeu demo` |
| Discover an existing project | `aiseeu discover` |
| Preview instrumentation (no code changes) | `aiseeu instrument --preview` |
| Inspect configured committed Go code (Helpdesk lab) | `aiseeu scan` |
| List available native connectors | `aiseeu connector list` |
| Local configuration and credential check | `aiseeu connector test datadog` |
| Synchronize a configured real source | `aiseeu sync datadog` |
| Source-specific report | `aiseeu connector report datadog` |
| Unified local analysis | `aiseeu analyze` |
| Evidence-backed retry report (Helpdesk lab) | `aiseeu report --format markdown` |
| Private browser dashboard | `aiseeu dashboard` |
| Connector contract | `aiseeu connector schema` |

### Connect to existing services

For an authorized real project, use `aiseeu connect SOURCE`, then
`aiseeu connector test SOURCE`, `aiseeu sync SOURCE` and `aiseeu dashboard`.
Provide the listed credential through your own local secret manager/environment;
never paste a key into an AI chat or commit it.

| Source | SOURCE | Local credential | Evidence |
| --- | --- | --- | --- |
| Datadog | `datadog` | `DD_API_KEY`, `DD_APP_KEY` | Scoped attempt telemetry |
| Google Cloud Billing | `google` | `AISEEU_GOOGLE_ACCESS_TOKEN` | Authorized BigQuery billing view |
| Langfuse Cloud | `langfuse` | `LANGFUSE_SECRET_KEY` | Generation metrics |
| LangSmith Cloud | `langsmith` | `LANGSMITH_API_KEY` | Workflow/LLM run metrics |
| OpenAI | `openai` | `OPENAI_ADMIN_KEY` | Reported costs, separate completion usage |
| Anthropic | `anthropic` | `ANTHROPIC_ANALYTICS_KEY` | Scoped workspace costs and usage |
| Cloudflare AI Gateway | `cloudflare` | `CLOUDFLARE_API_TOKEN` | Sampled requests and estimated costs |
| Custom HTTPS | `custom-NAME` | Optional dedicated `AISEEU_CUSTOM_*_TOKEN` | Canonical aggregate snapshot |

Native adapters are included in the review candidate; their real authenticated provider
compatibility must still be verified. The local test command does not contact the service.
OpenTelemetry ingestion is available for approved staging workloads; LangChain/LangGraph
can use this route. Other imports (including Replicate, AWS, Azure and quality evaluations)
remain experimental contributor workflows, not one-command live connectors.

## Use Claude Code or Codex

With the relevant coding client already installed, run from the project folder:

```sh
aiseeu integrate claude --apply
# Or:
aiseeu integrate codex --apply
```

Review the registration, then restart the client in the same project (also restart
after sync). One MCP serves every source in that project. Ask:

> Use AISeeU to explain the observed costs, model usage, latency, failures and retry
> evidence. Cite the code evidence when available. Distinguish estimates and unknowns
> from measurements; propose a validation plan without editing files.

Try the offline examples first. The MCP cannot contact providers, sync or change files;
the coding agent may need its own account and inference allowance.

## Build your own connector (Community)

Ask Claude Code or Codex:

> Use AISeeU Connector Builder to generate and validate a connector for our approved
> metrics endpoint. Test with a synthetic snapshot and present the manifest for approval.

The agent can generate a manifest, inspect the public contract and validate a test
snapshot. Only the developer approves installation and authorizes sync. The first
version supports declarative HTTPS endpoints returning AISeeU's canonical aggregate
snapshot and the fixed Cloudflare reference driver. Incompatible APIs need an adapter.
See the [Connector Builder tutorial](https://github.com/geomichelon/AISEEU/blob/main/docs/development/CONNECTOR_BUILDER.md).

## Hands-on tutorials: learn AISeeU by capability

**Version guide:** tutorials 1–12 target the experimental alpha.5 source-build
formula on macOS 15+ ARM64 (or the same source revision built on a development
host). Tutorials 13 and 14 require the alpha.6 and alpha.7 development builds
respectively. The binary-only alpha.2 Cask is a separate channel.
Always start with `aiseeu --version`. Use the offline exercises first; real
provider authorization, browser/agent acceptance and production readiness are
separate gates.

| Tutorial | What you will learn |
| --- | --- |
| [1. First finding](#tutorial-1-first-finding-offline) | Read a synthetic retry-cost finding |
| [2. Discovery and onboarding](#tutorial-2-discovery-and-onboarding) | Discover integrations in existing or new Git projects |
| [3. Native connectors](#tutorial-3-native-connectors) | Configure and explicitly collect scoped evidence |
| [4. Custom connector](#tutorial-4-build-a-custom-connector) | Map external JSON and validate a synthetic sample |
| [5. Dashboard and model registry](#tutorial-5-dashboard-and-model-registry) | Inspect source-specific metrics and model identities |
| [6. Model intelligence](#tutorial-6-model-intelligence) | Compare code, activity, reviewed bindings and catalog membership |
| [7. Observability and instrumentation](#tutorial-7-observability-and-instrumentation) | Collect sanitized staging attempt traces |
| [8. Cost and billing](#tutorial-8-cost-and-billing-intelligence) | Estimate costs and interpret billed aggregates |
| [9. Source code and recommendations](#tutorial-9-source-code-and-recommendations) | Link reviewed callsites to runtime evidence and validate improvements |
| [10. MCP and coding agents](#tutorial-10-mcp-and-coding-agents) | Use Claude Code or Codex with a project-scoped MCP |
| [11. Local governance](#tutorial-11-local-governance) | Restrict access and review members/audit |
| [12. Evaluation evidence](#tutorial-12-evaluation-evidence) | Analyze an offline Promptfoo projection |
| [13. Alpha.6 previews](#tutorial-13-alpha6-development-previews) | Lifecycle, incremental checkpoints and cross-run quality gates |
| [14. Alpha.7 extended discovery](docs/alpha7/tutorial.md) | Inspect committed declarations, gateway ambiguity and private identities offline |

### Tutorial 1: first finding (offline)

Install the alpha.5 source formula above and run from a fresh parent directory
outside an existing Git repository:

```sh
aiseeu --version
aiseeu demo
aiseeu examples
aiseeu example run northstar-helpdesk
cd northstar-helpdesk
aiseeu doctor
aiseeu analyze
aiseeu report --format markdown
aiseeu dashboard
```

**Expected result:** synthetic attempts, explicit retry links, estimated cost
coverage and a code-linked review finding, plus a private browser dashboard.
The demo and example are distinct fixtures; their numerical outputs need not
match. No inference, provider credentials or production data are required.
Never interpret synthetic amounts as actual charges or verified savings.
For a second offline lab (connector mapping and cloud-model metrics), return to
a fresh parent directory and use `aiseeu example run northstar-cloud-metrics`.
See [examples and ZIPs](downloads/README.md).

### Tutorial 2: discovery and onboarding

For a new application, commit an initial baseline first. For an existing
application, use a trusted, committed repository; for example, your local
Archmazing checkout. Run the preview before creating a workspace:

```sh
git status --short
git rev-parse HEAD
aiseeu discover --format json
aiseeu instrument --preview
aiseeu onboard --project myapp-staging
```

Review language/dependency hints, detected model identities, candidate source
locations and coverage. Discovery inspects bounded committed content only;
it does not read untracked secrets, execute application code, infer usage or
enable connectors. The instrumentation preview is guidance, not a patch.
If the workspace does not already exist and the proposed scope is correct:

```sh
aiseeu onboard --project myapp-staging --apply
aiseeu doctor
```

Alternatively use `aiseeu init` for explicit initialization; do not run both
initializers on the same workspace. The private `.aiseeu/` directory is pinned
to the selected project and committed revision. Do not overwrite or relabel
old evidence when the deployed revision changes. A reviewed migration/new
workspace is necessary. Alpha.5 supports partial delta discovery using
`aiseeu discover --since FULL_ANCESTOR_COMMIT --format json`; replace the
placeholder with a locally available full ancestor SHA. This is not a cached
complete scan. See [onboarding](docs/development/ONBOARDING.md) and
[assisted instrumentation](docs/development/INSTRUMENTATION_ADVISOR.md).

### Tutorial 3: native connectors

From an initialized non-example project, list sources and preview the
configuration flow. Datadog is an example; use only an authorized source:

```sh
aiseeu connector list
aiseeu connect datadog
aiseeu connector test datadog
```

Choose the approved region and remote project/environment. Obtain restricted
credentials via your own secret manager, not Git, command history or an AI chat.
`connector test` verifies local settings and credential presence, not remote
authorization. Only after explicitly approving the read and potential
provider charges:

```sh
aiseeu sync datadog
aiseeu connector report datadog
aiseeu analyze
```

Use the same pattern with explicit source IDs `google`, `langfuse`,
`langsmith`, `openai`, `anthropic`, `cloudflare`, or `replicate`
as appropriate. For Google billing, review the authorized BigQuery view,
query scope and byte cap; sync is terminal-only. Replicate is a limited
read-only preview of 1–10 owner-selected predictions, not account-wide
history. For billing and usage, never assume two sources cover equivalent
periods or sum overlapping data. Native provider access is experimental and
requires real authorized acceptance. See [native connectors](docs/development/NATIVE_CONNECTORS.md),
[Replicate](docs/development/NATIVE_REPLICATE.md) and the [source table above](#connect-to-existing-services).

### Tutorial 4: build a custom connector

Use a fixed approved HTTPS endpoint that returns a canonical aggregate snapshot
or event-shaped JSON compatible with the reviewed mapping engine. In a private
working directory, generate a draft:

```sh
aiseeu connector template custom-media https-json-map > manifest.json
```

Edit the draft's endpoint, remote scope, field pointers, paging and metric units
according to the API contract. Never enter credentials or raw prompts/outputs.
Create a private synthetic sample using the
[Universal Connector Engine contract](docs/development/UNIVERSAL_CONNECTOR.md),
then validate the draft and sample:

```sh
aiseeu connector validate manifest.json
aiseeu connector preview manifest.json sample.json
aiseeu connector install manifest.json
```

The final command is a dry run. Only from the intended initialized project (use the actual absolute paths
if the draft/sample are outside the project), and after review, install explicitly using
`aiseeu connector install manifest.json --apply`. For offline evidence, the
reviewed mapped sample can be imported with
`aiseeu connector ingest-sample custom-media sample.json --apply`.
Then run `aiseeu connector report custom-media` and
`aiseeu connector history custom-media`. Use `aiseeu sync custom-media`
only if the real endpoint and scope are independently approved and you
explicitly wish to contact it.

**Expected result:** source-scoped model groups and, if mapped and supplied,
multimodal image/video/audio/compute counters. Missing measurements remain
unknown; output duration does not imply billed units. See
[Connector Builder](docs/development/CONNECTOR_BUILDER.md).

### Tutorial 5: dashboard and model registry

```sh
aiseeu dashboard
# Optional live workspace:
aiseeu dashboard --live
```

Open the private URL or offline page reported by the CLI. In the Connector Hub,
search/select sources and inspect saved/configured status. Use Add connector
to draft a manifest, validate it and preview a redacted sample; only explicit
approved installation/sync changes state. The live server binds to loopback,
not a remote network; do not share the private session URL. Stop with Ctrl+C.
In AI Models, distinguish **detected committed references** from **observed
telemetry**. Examine the original metric, time window, source and coverage
rather than adding totals across sources. Engineering intelligence is available
after preparing an explicit snapshot in tutorial 9. See
[Connector Hub](docs/development/CONNECTOR_HUB.md).

### Tutorial 6: model intelligence

In an initialized, revision-pinned project with reviewed saved evidence:

```sh
aiseeu discover --format json
aiseeu models correlate
```

The report joins exact, case-sensitive provider/model identities from supported
committed references and positive saved activity groups. This does not prove
execution at a source line or actual callsite cost. A non-match is not proof
of non-use. For an independently reviewed, project/revision-scoped local
catalog or model-only environment-binding mapping, create files matching the
[model intelligence contract](docs/development/MODEL_INTELLIGENCE.md):

```sh
aiseeu models correlate --catalog /private/reviewed-models.json
aiseeu models correlate --bindings /private/reviewed-bindings.json
```

Unresolved dynamic references remain unresolved; AISeeU does not read the
actual environment value or secrets for this correlation. An optional
live, read-only model-list query is available from fixed endpoints for
OpenAI, Anthropic, Gemini Developer API (provider ID `google`), and Replicate
public models. Only in an approved non-example workspace with a local key:

```sh
aiseeu models catalog google --yes
aiseeu models correlate --provider google --yes
```

These commands contact the provider but do not run inference. A listing is
not proof of availability, entitlement, historical activity, or deployable
models. IDs may be private; review before sharing.

### Tutorial 7: observability and instrumentation

Run `aiseeu instrument --preview` against reviewed committed files before
adding instrumentation; confirm the real attempt boundary (including retries)
and the actual committed callsite marker. Use the existing application tracer
and an independently reviewed staging-only exporter. From the initialized
workspace, in a separate terminal:

```sh
aiseeu ingest serve --listen 127.0.0.1:4318
```

Check readiness from another terminal using
`curl http://127.0.0.1:4318/health`. Configure only sanitized **staging**
OTLP/HTTP protobuf traces at `http://127.0.0.1:4318/v1/traces`.
One span must represent one provider attempt, with explicit project and
deployed revision, operation and attempt IDs, reviewed callsite ID, actual
outcome, observed usage and explicit retry link where relevant. Do not redirect
production traffic, expose the receiver publicly or send prompts, responses,
images, identities, keys or arbitrary attributes. The local receiver is
experimental, bounded and lacks production auth/TLS.

After approved traces arrive, run `aiseeu analyze` and
`aiseeu report --format json`. Inspect attempts, errors, timeouts, confirmed
retries, p50/p95 and coverage. SQLite persistence and replay handling do not
prove the source captured every event. See
[OTLP receiver](docs/development/OTLP_RECEIVER.md) and
[multilingual instrumentation](docs/development/MULTILINGUAL_INSTRUMENTATION.md).

### Tutorial 8: cost and billing intelligence

Use an existing initialized project with real reviewed, sanitized runtime
evidence, or tutorial 1 for invented demo amounts. For real data, create a
versioned catalog containing the correct model, pricing profile, unit,
resolution, validity window and authorized rate/provenance, following the
[pricing format](docs/development/PRICING.md); place the reviewed catalog at
`.aiseeu/pricing.catalog`. No live rates are bundled. From that project:

```sh
REV="$(git rev-parse HEAD)"
# Substitute the project ID from your initialized config:
aiseeu cost estimate --project myapp-staging --revision "$REV" \
  --db .aiseeu/telemetry.sqlite --catalog .aiseeu/pricing.catalog
aiseeu report --format markdown
```

Interpret known estimated cost, unknown cost coverage, retry and failure
subtotals, and model/profile groups. Failure and retry costs may overlap.
Billing sources such as Google BigQuery, OpenAI and Anthropic report separate
provider aggregates; review scope, windows and units before any authorized
reconciliation. Never treat missing price/usage as zero or estimate as invoice.
See [BigQuery billing](docs/development/BIGQUERY_BILLING.md),
[OpenAI billing](docs/development/OPENAI_BILLING.md) and
[Anthropic billing](docs/development/ANTHROPIC_BILLING.md).

### Tutorial 9: source code and recommendations

In the reviewed staging project, substitute its exact initialized project ID
and actual committed files containing reviewed explicit callsite markers.
The database and selected committed revision must match. Do not invent markers
or infer attribution from a model name alone.

```sh
REV="$(git rev-parse HEAD)"
aiseeu report callsites --project myapp-staging --revision "$REV" \
  --repo "$PWD" --db .aiseeu/telemetry.sqlite --catalog .aiseeu/pricing.catalog \
  --file internal/gateway.go
aiseeu report recommendations --project myapp-staging --revision "$REV" \
  --repo "$PWD" --db .aiseeu/telemetry.sqlite --catalog .aiseeu/pricing.catalog \
  --file internal/gateway.go
```

Omit the optional catalog if you do not have a reviewed one; costs remain
unknown. Read exact source locations, runtime-only/ambiguous evidence,
sample coverage and deterministic candidates for retries, failures, latency
tails and cost benchmarks. The initial multicallsite report is bounded to
selected files and one runtime source, not a complete architectural analysis.

To validate a recommendation, privately save the original report and create an
owner-reviewed paired benchmark projection with equivalent cases, grading,
workload, cost basis and correct scope. Use
`aiseeu report validate-recommendation` with the exact arguments and
benchmark contract in
[Multilingual Source Cost](docs/development/MULTILINGUAL_SOURCE_COST.md).
Do not claim savings without measured evidence. To expose a private, bounded
projection in the MCP/dashboard after review:

```sh
aiseeu intelligence prepare --file internal/gateway.go --apply
aiseeu dashboard --live
```

Select Engineering intelligence to inspect its paginated views. The projection
is explicitly created once; it is not an auto-refreshing report and existing
files are not overwritten. See [Unified MCP](docs/development/UNIFIED_MCP.md)
for replacing the reviewed snapshot and including a validated benchmark.

### Tutorial 10: MCP and coding agents

From the intended project with saved evidence, preview registration for the
client you have installed. Choose **one** of the following:

```sh
aiseeu integrate claude
# or
aiseeu integrate codex
```

After checking the project/revision and client configuration, explicitly apply
the chosen registration using `aiseeu integrate claude --apply` or
`aiseeu integrate codex --apply`. Restart the client in the correct project
after registration or a new sync/snapshot; inspect its MCP tool list and
verify the connection. Codex registration may be user-level but is pinned
to this project; do not reuse it for another project.

Example prompt:
> Use AISeeU MCP to summarize the project's available source evidence, model
> usage, estimated and reported costs, latency, errors and retries. Identify
> callsite-linked findings where evidence exists. Cite the source and window,
> distinguish unknown values from zero, and propose a controlled validation
> plan. Do not edit files, run paid inference or claim verified savings.

MCP supports read-only project health, source metrics, evidence, reports,
model registry, Connector Builder assistance and explicitly prepared
intelligence views. It cannot sync providers, install connectors or modify
application files. The external coding agent may have its own permissions and
cost/privacy implications; independently review its proposed actions.

### Tutorial 11: local governance

In a private initialized project, choose the desired dashboard mode:

```sh
aiseeu dashboard --live --role viewer
# Or launch the owner-controlled local membership workspace:
aiseeu dashboard --live --team
```

Stop the previous local server before starting another. In team mode, use the
private owner URL to review the Team panel, issue a local member link, assign
owner-approved admin/developer/viewer capabilities, rotate or revoke member
credentials, and inspect the operation audit (owner/admin). Owner-only
membership changes are enforced server-side; viewer/developer cannot perform
admin operations. Member credentials expire after 24 hours, are stored only
as digests, and must never be shared in Git or chat. The viewer mode is
restricted and cannot read detailed engineering-intelligence views. This is
local capability-based access, not verified human identity, corporate SSO
or remote team hosting. The trusted OS owner can still access local CLI/MCP
and data. Keep the listener on loopback.

### Tutorial 12: evaluation evidence

Alpha.5 can analyze a private owner-reviewed completed Promptfoo v3 result
export with the contributor normalization workflow, then evaluate the
normalized projection in Rust. Do not upload raw prompts, outputs or
credentials to AISeeU or an agent. From a trusted **AISeeU source checkout**
with the matching version, review the private manifest and normalize:

```sh
python3 scripts/normalize_promptfoo.py --file /private/results.json \
  --manifest /private/manifest.json --output /private/projection.json
aiseeu eval promptfoo --file /private/projection.json \
  --project pilot --revision rev-1 --run quality-1
```

Replace the illustrative project/revision/run IDs with the exact reviewed
manifest scope; use the required schema and complete rectangular test grid
in [Promptfoo evaluation](docs/development/PROMPTFOO_EVALUATION.md).
The report includes outcomes, success rate, eligible fresh latency and
estimated cost coverage. Compare reviewed equivalent configurations within
a run using the documented baseline option. AISeeU does not launch Promptfoo,
call models, infer actual charges, rank models or establish statistical
significance. AWS/Azure, LiteLLM and Phoenix imports also have separate
experimental contributor workflows; see [advanced usage](docs/ADVANCED_USAGE.md).

### Tutorial 13: alpha.6 development previews

Use a local build of the combined alpha.6 candidate for the three examples.
The published alpha.5 formula and alpha.2 Cask lack these commands.
Do not run them on a live
workspace or downgrade an alpha.6 lifecycle-managed workspace to alpha.5
without reviewing the rollback boundary.

**A6-01: Connector Lifecycle Management** — [PR #38](https://github.com/geomichelon/AISEEU/pull/38),
[contract](https://github.com/geomichelon/AISEEU/blob/5c4c3af3ec26fe358e9aa94e6038d14c44a8171c/docs/development/CONNECTOR_LIFECYCLE.md).

```sh
aiseeu connector lifecycle datadog
aiseeu connector disable datadog
aiseeu connector disable datadog --apply
aiseeu connector enable datadog --apply
```

Test only an approved disposable configured connector. The first disable is
a dry run; the applied operation blocks sync before credential lookup,
retains prior evidence and is audited. Enable does not start sync.
Custom mapped connectors support validated reconfiguration and manifest
history; native scope-changing reconfiguration is deliberately restricted.
Owner/admin roles can manage lifecycle in the live dashboard.

**A6-02: Incremental Project Discovery** — [PR #36](https://github.com/geomichelon/AISEEU/pull/36),
[contract](https://github.com/geomichelon/AISEEU/blob/f800e310e1fb1327c321778fc77c4562551fd622/docs/development/INCREMENTAL_DISCOVERY_CHECKPOINTS.md).

```sh
aiseeu discover --write-checkpoint --format json
# After a reviewed committed change:
aiseeu discover --checkpoint --format json
```

Requires an initialized private workspace. The first command explicitly
writes a checkpoint; the second reads/reuses without writing. It reuses
eligible unchanged blobs, scans changes, removes deleted paths and falls
back safely for incompatible data. Inspect coverage and reuse counts;
no automatic connector activation. Use disposable repositories for the
preview and do not share workspace metadata.

**A6-03: AI Quality & Regression Gates** — [PR #37](https://github.com/geomichelon/AISEEU/pull/37),
[contract](https://github.com/geomichelon/AISEEU/blob/1bf53c320ed339df960e589854e770179972b3ae/docs/development/QUALITY_GATES.md).

Prepare two independently validated normalized Promptfoo projections,
an exact comparison manifest with artifact digests, owner-reviewed equivalent
test/grading/sampling conditions, and a reviewed policy with explicit
thresholds and coverage. Run:

```sh
aiseeu eval gate --baseline baseline.json --candidate candidate.json \
  --manifest comparison.json --policy policy.json \
  --confirm-equivalent-workload --format json
```

Exit codes: 0 passed, 1 known policy failure, 2 insufficient comparable
evidence, 3 invalid input. Known violations take precedence over missing
metrics; invalid input is rejected first. Compare success, eligible fresh
p95 and estimated cost only when comparable, never merge estimates into
production billing. No inference is executed. This enables explicit CI/CD
gates once the integrated release is approved.

### Suggested adoption path for an existing AI application (e.g. Archmazing)

1. Verify the installed alpha.5 version and run the offline example.
2. Discover the application's committed Go/Python/other supported source;
   review language, model and connector evidence. Initialize only the approved
   staging project.
3. Connect one existing authorized observability source first (or ingest
   approved sanitized OTLP attempt traces). Keep existing exporters and
   production paths unchanged.
4. Inspect source coverage, model registry, costs and performance in the
   dashboard. Compare source-scoped data rather than summing overlaps.
5. Review a single exact callsite, a recommendation and a matched benchmark
   with the engineering team. Use MCP for read-only analysis.
6. Once the alpha.6 integrated build is approved, test incremental discovery,
   connector lifecycle and an offline quality policy on a disposable staging
   fixture before wider use.

**Not yet shipped as stable functionality:** comprehensive architecture/complexity
analysis, CPU/memory profiling, automatic AI optimization or model routing,
commercial Pro/Okovia Cloud, enterprise SSO and remote organization-level RBAC.
Refer to the [roadmap](ROADMAP.md) for future scope.

## Learn more

- [Example projects and ZIP files](downloads/README.md)
- [Architecture of the candidate](https://github.com/geomichelon/AISEEU/blob/main/docs/architecture/ARCHITECTURE.md)
- [Roadmap](https://github.com/geomichelon/AISEEU/blob/main/ROADMAP.md)
- [Native connectors](https://github.com/geomichelon/AISEEU/blob/main/docs/development/NATIVE_CONNECTORS.md)
- [Experimental telemetry receiver](https://github.com/geomichelon/AISEEU/blob/main/docs/development/OTLP_RECEIVER.md)
- [Advanced usage and contribution](https://github.com/geomichelon/AISEEU/blob/main/docs/ADVANCED_USAGE.md)
- [Releases](https://github.com/geomichelon/AISEEU/releases) · [Official Homebrew tap](https://github.com/geomichelon/homebrew-tap)

AISeeU is not an inference gateway, does not automatically change application code,
does not treat missing evidence as zero, and does not claim verified savings or final
invoice totals. Customer credentials remain local and prompts/responses are not retained
by the native evidence contracts. See [LICENSE](LICENSE).
