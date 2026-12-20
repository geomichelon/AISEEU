<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first engineering intelligence connecting model telemetry, architecture, cost and evidence" width="100%">
</p>

# AISeeU

**AI & Software Engineering Intelligence**

Understand how your AI applications perform, what they cost, where they fail, and what to change — supported by evidence from your runtime and source code.

AISeeU is an Apache-2.0, local-first project built around a Rust core. **Standalone by default, interoperable by design.** The goal is an independent evidence integration and engineering intelligence layer, not an inference gateway or mandatory replacement for existing observability. It aims to connect AI observability, economics and software architecture so developers can validate improvements directly in their existing coding workflow.

> **Project status: v0.1 foundation in development.** An offline synthetic Rust demo, an experimental loopback OTLP/HTTP protobuf receiver with optional local SQLite persistence, a deterministic catalog-based cost estimate command, and a narrow committed-Go syntax/correlation CLI are available in this development branch. It is not a released v0.1, production telemetry collector, general-purpose source scanner, production MCP server or SDK. The integration examples farther below remain target experiences.

### Native connector setup (development candidate)

Start with the [simplified user guide](https://github.com/geomichelon/AISEEU/blob/main/docs/USAGE_TUTORIAL.md). Datadog, Google BigQuery, Langfuse, LangSmith, OpenAI and Anthropic have native Rust setup, scoped sync and local reports without Python or manual SQL in this review branch. See [native connector management](docs/development/NATIVE_CONNECTORS.md). Other connectors still use legacy experimental workflows until migrated. Public Homebrew distribution, authenticated staging and secure credential storage remain gated.

### One project, one intelligence layer (development candidate)

Use `aiseeu analyze` or `aiseeu dashboard` for connected evidence. Register Claude Code or Codex with `aiseeu integrate claude --apply` or `aiseeu integrate codex --apply`. Restart the client after syncing. See [unified MCP](docs/development/UNIFIED_MCP.md). No additional MCP server per provider.

### Connect OpenAI (development candidate)

```sh
aiseeu init
aiseeu connect openai
aiseeu sync openai
aiseeu dashboard
```

Use the approved OpenAI project ID and a protected `OPENAI_ADMIN_KEY` environment credential (not an inference key). The wizard defaults to the previous seven complete UTC days. The dashboard and MCP expose reported charges by line item and completion usage by model separately, with no automatic attribution, final-invoice claim or fabricated performance metrics. See [native OpenAI setup](docs/development/NATIVE_OPENAI.md). No Python, SQL or hand-written JSON. Live authorized validation and public distribution remain pending.

### Connect Anthropic (development candidate)

```sh
aiseeu connect anthropic
aiseeu sync anthropic
aiseeu dashboard
```

Use an authorized named Claude Console workspace and protected Analytics Admin credential.
See [native Anthropic](docs/development/NATIVE_ANTHROPIC.md). Reported costs and
usage are separate; authenticated beta validation is pending.

### Community Connector Builder (development candidate)

Add your own data sources with Claude Code or Codex using the existing AISeeU MCP.
The agent generates and validates a versioned manifest and synthetic snapshot;
you approve installation and sync. No Python or SQL required by AISeeU.
For the first reference connector:

```sh
aiseeu connect cloudflare
aiseeu sync cloudflare
aiseeu dashboard
```

Cloudflare AI Gateway provides sampled model-request counts and estimated cost,
not invoice totals. Custom HTTPS connectors join the same dashboard and MCP as
separate evidence sources. See the [Connector Builder guide](docs/development/CONNECTOR_BUILDER.md).
Live provider validation and public release remain pending.

### Integrated alpha.2 candidate (review branch, not released)

This branch consolidates the multilingual preview, marked source-cost report, optional Datadog/Langfuse imports, and owner-approved instrumentation patch workflow. See the [Community demonstration](docs/development/COMMUNITY_DEMO.md), [Observability connectors](docs/development/OBSERVABILITY_CONNECTORS.md), and [Approved instrumentation patch](docs/development/APPROVED_INSTRUMENTATION_PATCH.md). Combined CI, authenticated sessions, real staging evidence and public distribution are independent gates.

### Framework and gateway integrations (experimental)

LangChain/LangGraph use the existing OpenTelemetry path; owner-reviewed LangSmith and LiteLLM projected JSON exports can be normalized offline and imported into separate stores. See [framework connectors](docs/development/FRAMEWORK_CONNECTORS.md). This is a review increment, not a live API connector or release. Explicit individual provider-attempt metadata remains required.

### Google Cloud Billing / BigQuery (experimental)

The review-only `aiseeu billing reconcile` command reads a customer-provided, projected standard billing export and compares it with local catalog estimates for a selected provider and usage window. Billed export totals, credits, net and estimates remain separate; numerical variance requires explicit comparability confirmation and complete known-cost coverage. See [BigQuery Billing](docs/development/BIGQUERY_BILLING.md). No automatic cloud access, final-invoice claim, per-attempt allocation or MCP billing tools in this increment.

### OpenAI Costs and Completions Usage (experimental)

Project-scoped OpenAI Costs and Completions Usage pages can be normalized offline or through explicitly authorized read-only extraction, then analyzed with `aiseeu billing reconcile-openai`. The Rust report keeps provider-reported line-item costs and model usage separate from local estimates and attempts. See [OpenAI Billing](docs/development/OPENAI_BILLING.md) for private setup, credentials and scope restrictions. Authenticated staging validation remains open; the native snapshot exposes aggregate cost and usage through MCP in the review branch.

### Anthropic Usage and Cost Analytics (experimental beta)

A named-workspace projection supports offline imports or explicitly authorized bounded read-only extraction using the new Analytics beta API. `aiseeu billing reconcile-anthropic` reports aggregate model/type/token costs, usage and cache counters, data freshness and local estimate coverage, without claiming invoice finality. See [Anthropic Billing](docs/development/ANTHROPIC_BILLING.md); authenticated staging and MCP exposure remain gated.

### AWS CloudWatch / Azure Monitor operational metrics (experimental)

Read owner-reviewed aggregate snapshots offline using `aiseeu metrics cloud`. Bedrock model invocations, errors, throttles, tokens and maximum latency; Azure OpenAI deployment requests, tokens and maximum time to last token. Reports preserve unknown buckets and explicit zeros separately, and do not infer per-attempt attribution, retries, global p95 or costs. See [cloud operational metrics](docs/development/CLOUD_OPERATIONAL_METRICS.md). Live queries and MCP exposure remain gated.

### Phoenix / OpenInference (experimental)

Normalize a reviewed Phoenix span export offline, then use the existing preview/apply telemetry import into a dedicated store. Explicit individual provider-attempt boundaries, scoped identity, safe OpenInference usage mapping and replay protection are required. Optional selected span annotation scores are reported separately with `aiseeu eval phoenix`, including coverage by callsite. No live API query or automatic cross-source deduplication; see [Phoenix / OpenInference](docs/development/PHOENIX_OPENINFERENCE.md).

### Promptfoo quality evaluation (experimental)

Import a reviewed Promptfoo EvaluateSummary v3 grid offline using the private projection helper, then run `aiseeu eval promptfoo` for pass/fail/error counts, score coverage, fresh-response p95 latency and reported estimate coverage by configuration. A baseline comparison requires an explicitly equivalent test suite. No model invocation, billed-cost claim, production trace attribution or MCP evaluation access is implied. See [Promptfoo evaluation](docs/development/PROMPTFOO_EVALUATION.md).

### Azure / Microsoft Foundry billing (experimental)

Normalize a reviewed MCA ActualCost CSV offline and reconcile one Cognitive Services resource against stored Azure OpenAI or Azure AI Inference OTel estimates with `aiseeu billing reconcile-azure`. Signed charge groups remain separate from guarded Usage-only variance; no live Azure access, deployment-level allocation or final invoice is implied. See [Azure MCA billing](docs/development/AZURE_MCA_BILLING.md).

### AWS CUR 2.0 / Bedrock billing (experimental)

Owner-run Athena exports can be normalized offline and reconciled with stored Bedrock OTel cost estimates using `aiseeu billing reconcile-aws`. Signed unblended charge groups stay distinct from Usage-only variance; no final invoice, model allocation or live AWS connection. See [AWS CUR 2.0 billing](docs/development/AWS_CUR2_BILLING.md).

### Replicate prediction intelligence (experimental)

An explicit owner-selected prediction allowlist can be normalized offline or through bounded GET-only extraction. `aiseeu billing estimate-replicate` reports lifecycle, model/version timing, estimate coverage and reviewed public on-demand pricing, not actual charges. Private/deployment and failed/canceled/pending runs remain unpriced; no per-attempt correlation, invoice reconciliation or MCP exposure. See [Replicate Predictions](docs/development/REPLICATE_PREDICTIONS.md).

### Try the foundation (synthetic only)

```sh
cargo run --locked -p aiseeu-cli -- demo
cargo test --workspace --locked
```

See [Foundation development notes](docs/development/FOUNDATION.md) for the scope, expected fixture result and verification commands. No customer data, API credentials or provider calls are required for the demo.

### Homebrew installation

The planned public install is `brew install geomichelon/tap/aiseeu` (not yet available). For macOS 15+ Apple Silicon, the [Homebrew review candidate walkthrough](docs/development/HOMEBREW.md) installs the prebuilt, checksum-verified CI archive via a temporary local tap, with no Rust compilation. The [official Homebrew tap](https://github.com/geomichelon/homebrew-tap) now exists, with a review-only formula and a manual validation workflow. The installable formula and release remain approval-gated.

### Distribution candidates (development only)

CI builds unsigned native candidates for Ubuntu 22.04 x86-64 and macOS 15 Apple Silicon, with a local Homebrew installation test on macOS. These are review artifacts, not published releases. See [candidate packaging and proposed Homebrew installation](docs/development/DISTRIBUTION.md) for the workflow, checksums, platform limits and approval gates.

### Alpha acceptance (development only)

Use the [alpha acceptance protocol](docs/development/ALPHA_ACCEPTANCE.md) and [blank acceptance record](docs/development/ALPHA_ACCEPTANCE_RECORD.md) to evaluate an exact candidate. The persistent synthetic fixture helper prepares a private SQLite/Go/pricing snapshot, golden reports and copyable MCP registration commands without contacting model providers. Authenticated Codex and Claude Code sessions and the approved Archmazing staging pilot remain separate gates.

### Security and supply chain (development only)

See the [alpha security review](docs/development/SECURITY_REVIEW.md) and [security reporting policy](SECURITY.md). CI checks the locked dependency graph and creates a notice review inventory; no production approval or license clearance is implied.

### Marked multilingual source-cost report (experimental)

`aiseeu report source-cost` joins a unique reviewed marker in a committed source file with exact-revision telemetry, latency and catalog estimates, without claiming the retry policy or savings. See [Multilingual Source Cost](docs/development/MULTILINGUAL_SOURCE_COST.md).

### Multilingual structural preview (development increment)

Opt into native syntax inspection with `aiseeu instrument --preview --syntax tree-sitter --language python`. Unmarked non-Go candidates are review-only; the separate marked source-cost report connects location to runtime, and Go remains the sole retry-policy correlation rule. See [Structural Instrumentation](docs/development/STRUCTURAL_INSTRUMENTATION.md).

### Multilingual assisted instrumentation (development increment)

Use `aiseeu instrument --preview --language python` (or go, typescript, javascript, java, swift, csharp). The Go Tree-sitter parser remains the only source-correlation adapter; new lexical adapters supply committed invocation-location review hints and language-specific agent instructions, not runtime or structural verification. See [Multilingual Instrumentation](docs/development/MULTILINGUAL_INSTRUMENTATION.md).

### Assisted instrumentation for Go (development increment)

Use `aiseeu instrument --preview` or `aiseeu instrument --preview --file REL.go --format json` to obtain a committed-source review plan before initialization. The advisor locates supported marked and unmarked call candidates, reports same-block telemetry hints and required attribute hints not seen, and prepares instructions for Claude Code or Codex. It does not prove runtime instrumentation or edit files. See [Instrumentation Advisor](docs/development/INSTRUMENTATION_ADVISOR.md).

### Project discovery and guided onboarding (development increment)

Run `aiseeu discover` or `aiseeu discover --format json` from an existing committed repository before initialization. Review the dependency hints, bounded Go syntax candidates and coverage with `aiseeu onboard --project ID`; explicitly use `--apply` to initialize a private workspace and select a unique supported marker only when Go coverage is complete. No application source, pricing or exporter settings are changed. See [Discovery & Onboarding](docs/development/DISCOVERY_ONBOARDING.md).

### Existing-project onboarding (development only)

Initialize a private per-repository workspace with `aiseeu init`, inspect readiness with `aiseeu doctor`, and select a supported committed callsite with `aiseeu configure`. Use `aiseeu integrate claude` or `aiseeu integrate codex` to preview registration; `--apply` explicitly invokes the local official client. Approved pricing, staging telemetry and source mapping remain required. See [Existing-project onboarding](docs/development/ONBOARDING.md). No application code is modified.

### Experimental receiver (development only)

```sh
mkdir -p .aiseeu
cargo run --locked -p aiseeu-cli -- ingest serve --project pilot --revision rev-1 --listen 127.0.0.1:4318 --db .aiseeu/pilot.sqlite
```

See [OTLP receiver contract](docs/development/OTLP_RECEIVER.md) for the required explicit attempt attributes, protocol limits, and storage semantics. Omit `--db` for volatile memory; see [SQLite storage](docs/development/SQLITE_STORAGE.md) for scope and privacy limits. Do not route production telemetry into this alpha.

[Reference Architecture](docs/architecture/ARCHITECTURE.md) · [Roadmap](ROADMAP.md) · [License](LICENSE)

### Estimate costs locally (development only)

```sh
cargo run --locked -p aiseeu-cli -- cost estimate --project pilot --revision rev-1 --db .aiseeu/pilot.sqlite --catalog examples/pricing/synthetic.catalog
```

The example price file contains **invented fixture rates**, not live Gemini prices. The command reads SQLite without mutating it, and reports estimate coverage, unknowns, failed-attempt and retry subtotals, grouped by explicit provider/model/profile/resolution. See [Pricing Engine](docs/development/PRICING.md) for real catalog setup.

### Go code intelligence (development only)

```sh
REV=$(git -C /path/to/repo rev-parse HEAD)
cargo run --locked -p aiseeu-cli -- code scan --project pilot --revision "$REV" --repo /path/to/repo --file internal/gateway.go
cargo run --locked -p aiseeu-cli -- analyze retry-cost --project pilot --revision "$REV" --repo /path/to/repo --callsite generate --db .aiseeu/pilot.sqlite --catalog examples/pricing/synthetic.catalog --file internal/gateway.go
```

The narrow Go syntax rule requires an explicit callsite marker and exact committed revision; it reports candidates and only correlates supported, unambiguous markers with scoped runtime data. See [Go scanner contract](docs/development/GO_SCANNER.md). Real project and price validation remain pending.

### Structured reports and read-only local MCP (development only)

The `report retry-cost --format json|markdown` and `mcp serve` commands expose the same fixed, explicitly configured source/runtime/price snapshot. See [Reports and MCP](docs/development/REPORTS_MCP.md) for arguments and configuration examples for Codex and Claude Code. Synthetic protocol smoke tests do not establish real client-session compatibility. The [official CLI acceptance suite](docs/development/OFFICIAL_MCP_ACCEPTANCE.md) tests credential-free client transport separately; inspect CI results for actual outcomes. Authenticated model-driven sessions remain a release gate. The [release plan](docs/development/RELEASE_PLAN.md) is approval-gated.

## One end-to-end finding first

AISeeU is not starting with four separate, shallow engines or only a cost dashboard. The first release, **v0.1 — Retry & Cost Intelligence**, will prove a vertical slice that crosses the layers:

- **Observe:** collect existing OpenTelemetry traces, latency, failures and retries.
- **Attribute:** estimate model costs, preserving price versions, unknown values and coverage.
- **Analyze:** locate a supported model invocation and retry/timeout policy in the exact Go source revision.
- **Correlate:** link runtime, cost and code evidence in a single finding.
- **Recommend:** explain a candidate improvement, limitations and a test plan.
- **Verify:** compare baseline and candidate before merging changes.

An illustrative finding (synthetic, not actual customer or Archmazing data):

> An invocation contributes 41% of recorded weekly estimated AI cost. 18 of 100 observed attempts are retries; timeout-related retries map to a policy in a specific source revision. Confidence: medium. Evaluate an alternative retry policy or fallback on the same workload, verifying cost, latency, success and quality. Savings are unknown until measured.

The initial pilot is Archmazing's Go-based backend and existing OpenTelemetry stack, subject to discovery and verification. Full provider billing reconciliation (starting with BigQuery), broader providers, benchmarks, architecture rules and complexity analysis will follow as additional vertical slices.

## Architecture

```mermaid
flowchart TD
    App["Customer application"] --> Provider["Customer's model provider"]
    App --> OTel["Existing OpenTelemetry exporter"]
    OTel --> Input["Local OTLP receiver"]
    Framework["LangChain instrumentation, later"] -.-> OTel
    Sources["Datadog / Langfuse, optional future"] -.-> Adapters["Read-only source adapters"]
    Adapters -.-> Telemetry
    Adapters -.-> Cost
    Repo["Approved Go source & revision"] --> Scan["Tree-sitter scanner"]
    Bill["Provider billing, v0.2"] -.-> Cost["Economics engine"]
    Input --> Telemetry["Telemetry engine"]
    Input --> Cost
    Telemetry --> Correlation["Evidence Correlation Engine"]
    Cost --> Correlation
    Scan --> Correlation
    Correlation --> Findings["Findings & validation plan"]
    Findings --> Store[("Local SQLite")]
    Store --> CLI["CLI / reports"]
    Agent["Codex / Claude Code; Hermes / Cursor later"] --> MCP["Local read-only MCP"]
    FutureAgent["Future AISeeU Engineering Agent"] -.-> MCP
    MCP --> Store
    Store -. "Consent-based export, future" .-> Cloud["Okovia Cloud"]
```

**Architectural choices:** Rust and Clean Architecture; OTLP-first ingestion; local SQLite; Go-first tree-sitter rules; revision-aware Evidence Correlation Engine; deterministic findings before optional AI explanation; no mandatory model gateway. Python integration is planned after the first slice. Other native bindings and multi-language semantics follow proven needs. The full [architecture RFC](docs/architecture/ARCHITECTURE.md) defines contracts, privacy, costs, product boundaries, release criteria and ADRs.

## Integration strategy

AISeeU will run independently using OpenTelemetry and local SQLite, or reuse the telemetry a customer already collects. Production inference remains directly between the application (or its existing gateway) and its chosen model provider. AISeeU does not proxy or route those requests.

| Integration | Role | Proposed scope |
|---|---|---|
| OpenTelemetry | Vendor-neutral runtime evidence | v0.1, no mandatory observability vendor |
| BigQuery billing | Aggregate reconciliation | v0.2 |
| Gemini, OpenAI, Anthropic, Replicate | Usage, price and opt-in benchmark evidence | Gemini pilot first, broader v0.3 |
| LangChain | Optional instrumentation of chains, tools, retrieval and model attempts | v0.3+ |
| Datadog / Langfuse | Read-only import of authorized telemetry | v0.4+ candidate adapters |
| Promptfoo | Evaluation outcomes, score, latency and estimate coverage | Offline v3 review candidate |
| AWS CloudWatch / Azure Monitor | Model/deployment operational aggregate evidence | Offline review candidate |
| Phoenix / OpenInference | Reviewed runtime span and annotation evidence | Offline review candidate |
| Sentry, LangSmith | Additional sources | Demand-driven, verified per integration |
| Git / GitHub | Source revision and optional CI context | Local first; remote later |
| Codex / Claude Code | Read-only MCP clients | v0.1; Hermes and Cursor later candidates |

Customer-owned observability accounts (BYOO) and model accounts (BYOK) stay under customer control, including subscription, usage and applicable query/egress fees. No Datadog or Langfuse purchase is required. Credentials remain in customer-controlled secret stores or environment references. Do not double-count overlapping trace imports or assume missing fields are zero.

**Example:** a LangChain RAG application produces instrumented chain, model and retrieval spans; Datadog holds its authorized runtime telemetry. AISeeU could import or consume OTLP, link retries and estimated costs to the exact local source revision, and offer a testable finding to Codex. A source change is externally approved, and improvements are verified against equivalent workload and quality. This is an illustrative future workflow, not an implemented connector.

See the architecture's [integration feature catalog](docs/architecture/ARCHITECTURE.md#124-integration-feature-catalog-planned) for I01–I15.

## Fit into your existing developer workflow

1. Authorize the project and route supported OpenTelemetry traces to a local AISeeU receiver.
2. Collect evidence, scan the relevant source revision and generate a local retry-cost finding.
3. Ask Codex or Claude Code to inspect the finding through MCP.
4. Review options and risks, approve and implement changes using your normal workflow.
5. Test the candidate against an equivalent baseline and record the measured result.

Illustrative CLI target — **not yet implemented**:

```bash
aiseeu init --mode local
aiseeu doctor
aiseeu ingest serve --listen 127.0.0.1:4318
# Configure the existing exporter separately; then in another terminal:
aiseeu scan .
aiseeu analyze --rule retry_cost
aiseeu report --period 7d --format markdown
```

Illustrative MCP client configuration — requires a future released AISeeU binary:

```bash
# Codex
codex mcp add aiseeu -- aiseeu mcp serve

# Claude Code (project scope)
claude mcp add --transport stdio --scope project aiseeu -- aiseeu mcp serve
```

MCP is read-only with respect to source/configuration; the coding agent does not gain permission to run arbitrary commands via AISeeU. OTLP ingestion is a separate explicitly started receiver. Agent clients remain responsible for permissions and changes; a local MCP response can be processed by the agent's service according to its configuration.

## Roadmap

| Milestone | Goal |
|---|---|
| v0.1 | Retry & Cost Intelligence — one complete evidence-driven finding |
| v0.2 | Billing Reconciliation, starting with authorized Google Cloud billing data |
| v0.3 | Model Performance Intelligence — provider comparisons, benchmarks and optional LangChain mapping |
| v0.4 | Architecture Intelligence — additional source/rule correlation; first external observability adapter candidate |
| v0.5 | Complexity Intelligence — hypotheses and measured performance |
| Community 1.0 | Complete the planned 17-feature matrix, connector contracts and release hardening |
| Future AISeeU Agent | Separately gated read-only specialist, then approval-gated validation and controlled workflows |

See the [detailed roadmap](ROADMAP.md) for tasks and release gates. These are future milestones, not releases already available.

## Future AISeeU Engineering Agent

First, make existing coding agents more informed through read-only MCP. Later, if adoption and evidence quality justify it, introduce a first-party specialist agent for proactive engineering investigations, scheduled evidence reports, revision-linked recommendations and controlled verification.

The agent will use the same Evidence Correlation Engine rather than inventing facts, support customer-owned model access or local hardware, and record approved findings and outcomes as scoped memory. Any paid benchmark, source change or PR handoff requires explicit scoped approval and independent validation. No default arbitrary shell, automatic merge, production deployment or self-modifying policies. Hermes is an external agent integration candidate, not a dependency or a product being replicated. Packaging and launch timing are subject to validation; see the [agent architecture](docs/architecture/ARCHITECTURE.md#143-future-aiseeu-engineering-agent).

## Product direction

| | Community | Pro (planned) | Okovia Cloud (planned) |
|---|---|---|---|
| Focus | Local engineering intelligence | Advanced local correlation and simulation | Organizational AI governance |
| Distribution | Free, Apache-2.0 open source | Commercial local edition | Optional SaaS |
| Evidence | Local, incremental finding families | Advanced, cross-repository | Shared service and team views |
| MCP | Local, read-only | Local advanced tools | Optional remote organizational tools |
| External sources | Optional basic read-only connectors | Advanced cross-source mapping | Scoped organizational connectors |
| Future specialist agent | Evidence workflow; packaging TBD | Advanced local workflows, demand-gated | Organization-scoped policies and audit |
| AI consumption | Customer's provider or local hardware | BYOK | Customer-controlled integration |

The open Community core does not require a cloud account, licensing service or AISeeU-owned model subscription. Pro and [Okovia](https://okovia.com/) remain separate future offerings and are not prerequisites.

## Distribution evidence (development candidates)

Native candidate CI prepares a CycloneDX 1.5 SBOM, third-party notice bundle,
binary/lockfile hashes and linkage evidence per supported target. These are
review artifacts, not a public release or an independent compliance guarantee.
A separate, approval-gated main-branch workflow path is prepared for keyless
artifact attestations; it is not executed for PR builds. See the
[provenance and verification guide](docs/development/PROVENANCE.md).

## Privacy and trust

- Local-first processing, no mandatory cloud export.
- No raw prompts, responses, images or secrets by default.
- Evidence carries source, revision, coverage, confidence and limitations; unknown cost is not zero.
- Explicit approval/budget for paid model evaluations. No automatic patches or paid actions through MCP. Any future agent action capability is a separate opt-in, scoped and audited interface.
- Deterministic validation and project review remain independent of agent output.

## Contributing

Architecture feedback, reproducible synthetic examples and integration ideas are welcome through [GitHub Issues](https://github.com/geomichelon/AISEEU/issues). Please avoid including private source, API keys, customer information or unredacted telemetry. The project is at its earliest stage; implementation starts with the v0.1 vertical slice.

## License

AISeeU Community is licensed under the [Apache License 2.0](LICENSE) (SPDX: `Apache-2.0`). The license applies to the contents of this repository; separate commercial AISeeU Pro and Okovia Cloud components are not included unless explicitly released under this license.

---

**Observe. Correlate. Improve. Verify.**

