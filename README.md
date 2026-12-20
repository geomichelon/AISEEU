<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first engineering intelligence connecting model telemetry, architecture, cost and evidence" width="100%">
</p>

# AISeeU

**AI & Software Engineering Intelligence**

Understand how your AI applications perform, what they cost, where they fail,
and what to change — using evidence from runtime and source code.

AISeeU Community is an Apache-2.0, local-first project built around a Rust core.
It is an independent evidence integration and engineering intelligence layer,
not an inference gateway, model proxy or mandatory replacement for your existing
observability platform.

> **Development preview:** the default branch contains documentation and examples.
> The [alpha.2 review candidate](https://github.com/geomichelon/AISEEU/tree/513e3d52813903ea4376c6326cf43088d37e6e47)
> has passed four PR CI workflows. Its implementation is still in stacked
> review branches. This is not a new public binary, production observability
> platform, or stable SDK. Real authenticated coding-agent sessions and
> real staging/provider validations remain separate gates.

[Start here: user tutorial](docs/USAGE_TUTORIAL.md) · [Architecture](docs/architecture/ARCHITECTURE.md) · [Roadmap](ROADMAP.md) · [License](LICENSE)

## Get started

### Install from reviewed source

On a supported evaluation host (macOS 15+ Apple Silicon or Ubuntu 22.04 x86-64)
with Rustup, the native build tools and Git:

```sh
git clone https://github.com/geomichelon/AISEEU.git aiseeu-preview
cd aiseeu-preview
git checkout --detach 513e3d52813903ea4376c6326cf43088d37e6e47
cargo build --release --locked -p aiseeu-cli
export PATH="$PWD/target/release:$PATH"
aiseeu --version
aiseeu demo
```

Expected version: `aiseeu 0.1.0-alpha.2`. The demo is synthetic and does not
call models or need credentials.

The intended public installation is `brew install geomichelon/tap/aiseeu`
once a compatible release and formula are published. Check
[GitHub Releases](https://github.com/geomichelon/AISEEU/releases) and
[Homebrew tap](https://github.com/geomichelon/homebrew-tap) first.
Do not assume an older binary contains candidate features. See
[installation and verification](docs/USAGE_TUTORIAL.md#1-install-once).

### Download examples

| Example | What you will learn | Download |
|---|---|---|
| Northstar Helpdesk | Go retry and cost correlation, synthetic OTLP, SQLite, reports, MCP | [ZIP](downloads/northstar-helpdesk.zip?raw=true) · [Source](examples/northstar-helpdesk/) |
| Northstar Cloud Metrics | AWS CloudWatch and Azure Monitor aggregate metrics, coverage, known vs unknown values | [ZIP](downloads/northstar-cloud-metrics.zip?raw=true) · [Source](examples/northstar-cloud-metrics/) |

Unzip a pack and follow its README. Both are fictional, credential-free labs
using invented data. No actual provider charge, customer log, or savings claim
is implied. The example packs are Apache-2.0 source and fixtures, not binaries.

### Adopt in an existing or new project

From a trusted committed Git repository, after installing the candidate:

```sh
aiseeu discover
aiseeu instrument --preview
aiseeu onboard --project myapp-staging
```

Review first; explicitly apply to create the private workspace:

```sh
aiseeu onboard --project myapp-staging --apply
aiseeu doctor
```

Then select a supported callsite if needed, supply an approved price catalog,
and collect sanitized staging telemetry. Follow the
[complete tutorial](docs/USAGE_TUTORIAL.md#3-use-aiseeu-with-your-existing-application)
before analysis. AISeeU does not reconstruct historical usage from code or
automatically instrument your application.

Once configured, preview local MCP registration with
`aiseeu integrate claude` or `aiseeu integrate codex`, and apply only after
reviewing the plan. The current read-only MCP exposes six scoped tools for
health, findings, reports and evidence. New cross-connector intelligence is
planned.

## What the candidate can do

| Capability | Review candidate scope |
|---|---|
| Project discovery and onboarding | Committed-source hints, private revision-pinned configuration |
| Assisted instrumentation | Bounded multilingual previews, owner-approved patch workflow |
| Runtime evidence | Loopback OTLP/HTTP protobuf receiver, SQLite, explicit attempt IDs |
| Source/cost correlation | Narrow Go retry/timeout rule and marked source-cost reports |
| Reports | Known estimate coverage, errors/retries, code evidence, validation plans |
| MCP | Read-only stdio for Codex and Claude Code; authenticated model acceptance separate |
| Datadog / Langfuse | Optional bounded authorized import; independent source stores |
| LangChain / LangGraph / LangSmith / LiteLLM | Existing OTLP path and reviewed offline adapters |
| Billing | Reviewed BigQuery, OpenAI, Anthropic, AWS CUR and Azure MCA aggregates |
| Replicate | Reviewed prediction lifecycle/timing and pricing estimates |
| Promptfoo / Phoenix | Reviewed evaluation grids and OpenInference spans/annotations |
| CloudWatch / Azure Monitor | Reviewed aggregate operational metrics, explicit missing buckets |

See the [connector tutorial](docs/USAGE_TUTORIAL.md#6-explore-additional-integrations)
for individual contracts and restrictions. Experimental connectors are not
unrestricted live APIs and do not imply production validation. Actual
invoice finality, broad automated architecture/complexity analysis and
cross-source MCP recommendations are not established.

## One end-to-end finding first

AISeeU correlates explicit attempts, known catalog estimates and a supported
callsite in the exact committed source revision. For example, the Northstar
Helpdesk lab produces two unique synthetic attempts, one timeout-related retry,
a known estimate of USD 0.200004 and a retry estimate of USD 0.100002.
Actual charges and verified savings are unknown. The recommended next step is
a controlled comparison of equivalent workloads with quality, success, latency,
estimate and coverage guardrails.

## Architecture

```mermaid
flowchart TD
    A[Customer application] --> P[Customer model provider]
    A --> T[Existing OTLP exporter]
    T --> S[(Scoped local SQLite)]
    X[Reviewed external exports] --> R[Source adapters]
    R --> E[Separate evidence and aggregate reports]
    S --> C[Evidence correlation]
    G[Committed source and revision] --> C
    B[Reviewed price catalog] --> C
    C --> Q[CLI reports and read-only MCP]
    Q --> M[Codex / Claude Code]
    Q -. planned .-> D[Local web dashboard]
    E -. planned MCP Intelligence .-> Q
    D -. optional future .-> O[Okovia Cloud]
```

Rust, Clean Architecture, local SQLite, OTLP-first ingestion and deterministic
evidence remain the foundation. Separate sources are not silently merged
or double counted. Model inference stays on the customer's existing path.
See the [architecture RFC](docs/architecture/ARCHITECTURE.md) and
[roadmap](ROADMAP.md) for the planned scope.

## Product editions — direction, not released features

| | Community (open source) | Pro (planned, commercial local edition) | Okovia Cloud (planned) |
|---|---|---|---|
| Goal | Understand one project's evidence | Optimize continuously across projects | Govern an organization's AI ecosystem |
| CLI / runtime / MCP | Local open core | Open core + advanced modules | Organization-scoped capabilities |
| Web dashboard | Planned open-source local single-project view | Planned multi-project dashboard and comparisons | Planned shared cloud views |
| Analysis | Foundational reports and evidence | Advanced architecture/complexity hypotheses, profiling, simulations and benchmarks | Governance and organization-wide analytics |
| Automation | Human-reviewed recommendations | Advanced CI gates and approval-gated agent workflows | Organization policies, audit and collaboration |
| AI access | Customer's provider or local hardware | Customer's provider or local hardware | Customer-controlled integration |

The proposed Community dashboard is open source under Apache-2.0, designed
around **one selected local project at a time**. Users may still configure
multiple independent repositories with the free CLI/MCP and switch between
them; no cloud signup, license server or persistent project quota is required.
Pro is intended to add integrated multi-project views, cross-project history,
alerts, richer analysis and controlled automation. The Community source may
be modified or forked under its license; its UI scope is a product design,
not a restriction on legal use. Neither the dashboard nor the commercial
editions is implemented by this documentation update.

[Okovia](https://okovia.com/) remains an optional future offering, not a
prerequisite for Community.

## Privacy and trust

- Local-first, no mandatory cloud export.
- No prompts, responses, images or secrets by default.
- Evidence records scope, source, revision and limitations; unknown is not zero.
- Existing observability accounts are optional and customer-funded. Paid model
  evaluations require explicit approval and budget. Agent clients may process
  approved evidence under their own account terms.
- No automatic source edits, arbitrary shell, paid actions or unapproved
  deployment through the read-only MCP.

## Contribute

Open a [GitHub issue](https://github.com/geomichelon/AISEEU/issues) with
reproducible synthetic cases, feature ideas or architecture feedback. Do not
include private source, credentials or unredacted telemetry.

AISeeU Community is licensed under the [Apache License 2.0](LICENSE).
Separate future commercial modules are not included unless explicitly
released under that license.

**Observe. Correlate. Improve. Verify.**
