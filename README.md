<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first AI and software engineering intelligence" width="100%">
</p>

# AISeeU Community

**One place to understand your AI applications.**

Connect your existing AI and observability tools. Inspect model usage, costs,
latency, errors, retries and code-linked evidence in a local dashboard or your
coding agent. Built in Rust, open source under Apache-2.0.

> **Public experimental alpha.2** — [GitHub release](https://github.com/geomichelon/AISEEU/releases/tag/v0.1.0-alpha.2) and [Homebrew tap](https://github.com/geomichelon/homebrew-tap) are published. Native distribution and provenance CI passed, including installation from the public release URL. Live provider authorization, authenticated agent sessions, a staging pilot and a clean end-user Mac check remain pending. Not production-ready.

## Install AISeeU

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

### Alpha.6 development — Offline quality gates

This feature branch adds `aiseeu eval gate` for owner-reviewed equivalent local
evaluation workloads, with explicit policies and distinct pass, fail,
insufficient-evidence and invalid-input results. See the
[quality gate contract](docs/development/QUALITY_GATES.md) for schemas, coverage,
numeric semantics and limits. This branch does not publish alpha.6 or change the
published alpha.5 binaries, Homebrew formula or Cask.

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
Alpha.5 is the next experimental source-formula candidate. Check the [tap](https://github.com/geomichelon/homebrew-tap) for the currently approved revision and version. No prebuilt alpha.5 release is authorized by this source-channel update.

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

The opt-in live workspace (`aiseeu dashboard --live`) now supports native non-secret settings, local credential checks, custom manifest validation/installation, redacted sample previews and explicitly authorized sync for supported sources. Google billing sync remains terminal-only, and API keys stay in environment or the opted-in macOS Keychain. Live provider-catalog discovery remains planned. See [Alpha.4 Connector Hub](docs/development/CONNECTOR_HUB.md).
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
