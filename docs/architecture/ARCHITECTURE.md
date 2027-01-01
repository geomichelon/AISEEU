# AISeeU — Reference Architecture

**Rust core, Clean Architecture, local-first, evidence-driven AI & Software Engineering Intelligence**

Revision 5 | December 17, 2026 | Status: architecture RFC, implementation not yet released

Scope: AISeeU Community v0.1 through v1.0, with separate future AISeeU Pro and Okovia Cloud products, optional third-party integrations, and a gated future AISeeU Engineering Agent. Community is licensed under [Apache-2.0](../../LICENSE). The roadmap is maintained in [ROADMAP.md](../../ROADMAP.md).

> This is a target architecture, not a claim about implemented or audited software. The v0.1 release proves one end-to-end finding rather than shipping a broad collection of partially built modules. Commands, data contracts, tools, budgets, and SLOs in this RFC are proposed and must be validated. Preserve existing external SDK contracts during any future migration.

### Developer experience — native connector management

The first native slice adds the CLI composition adapter for Datadog and BigQuery. It reuses the existing external-attempt validator, source-isolated SQLite port, billing aggregate and reconciliation services. The adapter has a revision-scoped configuration, fixed HTTPS hosts, bounded requests, parameterized internal SQL, explicit synchronization and no persisted credentials. Other user-facing adapters must migrate to Rust before claiming a Python-free distribution for them. Future credential-store, dashboard and MCP ports must reuse the same authorization and source-isolation boundaries. No unrestricted cross-source merge or arbitrary query execution. See [native connector contract](../development/NATIVE_CONNECTORS.md).

### Community Connector Builder v1 — development candidate

The Community edition exposes a declarative connector contract under Apache-2.0. The pure Rust report layer validates versioned manifest and snapshot values; application/CLI orchestration owns approval, project/revision scope and local registration; infrastructure adapters own bounded TLS requests and private snapshot persistence. Presentation (CLI, dashboard and the existing project MCP) consumes the same source-scoped aggregate model. No separate inference gateway or additional MCP server is required.

- **Drivers:** custom HTTPS JSON returns the canonical snapshot with exact connector/project/revision/window; Cloudflare AI Gateway is the first fixed GraphQL read-only reference adapter, returning sampled request counts and estimated USD cost by provider/model.
- **MCP:** discover contract/driver, generate manifest, validate manifest, test synthetic snapshot and inspect saved status; each operation is read-only and in memory. No token access, arbitrary code execution, filesystem mutation or network contact by MCP.
- **Trust boundary:** developer reviews endpoint, purpose, credential variable and window, then explicitly installs using CLI; installation is immutable and revision-pinned. Dedicated custom credential environment variable, redirects disabled, bounded input and rows, strict fields with unknown metrics null. An endpoint must be trusted; this is not an execution sandbox.
- **Evidence:** private registry and snapshots are bound to manifest digest and scope. Provider aggregates remain separate; sampling and unknown coverage are visible, estimates are not charges and scope does not prove source-code attribution.
- **Validation gates:** contract and synthetic integration tests, CI, real Cloudflare staging authorization/query compatibility, and actual Codex/Claude client turns. Custom executable plugins, flexible API mapping DSL, OAuth lifecycle, registry updates/removal and signed shared catalog are subsequent work.

See [Community Connector Builder guide](../development/CONNECTOR_BUILDER.md).

### Alpha.5 model intelligence — proposed development increment

The CLI composes committed discovery with the existing revision-scoped read-only overview
and an optional user-supplied catalog. The join uses exact case-sensitive provider and model
identity; it does not guess aliases or promote a generic connector's name to provider identity.
Validated native usage rows and local/Datadog activity rows with an explicit provider can
match a static hint. Aggregate billing and unsupported observability sources remain separate.
The output retains each committed reference and per-source matched group counts; it cannot
establish which reference executed, attribute costs to lines, or establish actual availability.

A bounded local catalog contract with explicit project/revision/capture time is an isolated
evidence input, not a pricing catalog or a live provider response. The native listing candidate adds explicitly authorized fixed-endpoint GETs,
credential-header separation, bounded pagination, an in-memory provider listing
and exact correlation with vetted references. Public Replicate listings are separate
from credential-visible lists. No provider response is persisted, and scope does
not prove account identity, entitlement or invocation capability. A bounded committed lexical environment-reference candidate adds
allowlisted variable names and optional reviewed project/revision mappings.
It never reads effective environment values or secret/configuration files;
reviewed identities remain assertions and are distinct from runtime observation.
A multi-callsite inventory candidate validates one revision-scoped runtime
snapshot before partitioning deduplicated attempts against explicit marker IDs
in bounded selected committed files. Only unambiguous markers receive
per-location metrics; unmatched and ambiguous attempts stay unattributed.
Optional reviewed pricing yields known estimated subtotals and missing coverage,
never actual charges or verified savings. Selected-file identity is not
project-wide marker uniqueness, deployment attestation or causation.
See [model intelligence](../development/MODEL_INTELLIGENCE.md) for the joins.

### Alpha.7 extended discovery candidate

The [configuration scanner](../development/EXTENDED_MODEL_DISCOVERY.md) reads
allowlisted committed Git blobs and recomputes gateway ambiguity on every
scan. The CLI owns bounded parsing and optional private map validation.
Application vocabulary constrains the evidence emitted by discovery and
accepted by report readers. The configuration projection is separate from
line-based source references and observed activity. Dashboard and MCP reuse
the private prepared snapshot without arbitrary paths or provider access.
Effective routing, verified deployment and provider acceptance remain outside
this increment.

### Implementation checkpoint (development branch)

The eight-crate Rust workspace now implements a bounded local OTLP receiver, optional SQLite v2, configurable token/image price estimates, and a narrow revision-checked Go syntax adapter (`aiseeu-go`) with a local `analyze retry-cost` use case. A synthetic golden case connects an explicitly annotated source candidate, a timeout-linked retry and a known estimated cost subtotal. This is a development checkpoint, not the v0.1 release gate: real Archmazing validation, live Codex/Claude Code interoperability, semantic source coverage and baseline/candidate verification remain pending. The local report and MCP adapters share a scoped immutable startup snapshot; see [Reports and MCP](../development/REPORTS_MCP.md). See [Go scanner contract](../development/GO_SCANNER.md), [pricing contract](../development/PRICING.md), [receiver contract](../development/OTLP_RECEIVER.md) and the roadmap.

## 1. Vision and goals

AISeeU connects runtime model behavior, economic impact, and software structure so engineers can understand what to change and verify the result. The primary technical asset is the **Evidence Correlation Engine**, not a standalone dashboard, scanner, model gateway, or LLM-generated advice.

The local Rust core normalizes telemetry, calculates costs, analyzes authorized code, links independent evidence, and produces reproducible findings. CLI and MCP use the same domain and application services. Native language wrappers can be introduced later; OpenTelemetry is the initial capture boundary. Applications continue calling their providers directly. AISeeU is standalone by default and interoperable by design: it can reuse existing observability and framework instrumentation through optional customer-authorized source adapters, without becoming another required observability platform. The future Engineering Agent is a separate orchestration layer over the same evidence contracts, not a new source of truth.

Goals: assess latency, timeouts, errors, retry rates, usage, throughput, model cost, and task quality; attribute spend by operation, feature, environment, and pseudonymous customer where authorized; distinguish measured facts, estimates and hypotheses; correlate observations to a source revision and policy; compare before and after controlled changes. Community must produce useful work without an account, commercial backend, or LLM subscription owned by AISeeU.

Non-goals for the core and initial releases: a universal LLM gateway, autonomous code rewriting, guaranteed compliance, complete APM replacement, universal Big-O proof, access to internal model computation, or guaranteed attribution of invoice rows to individual invocations. The initial release will not implement all languages, providers, profiling, billing connectors, or evaluation frameworks.

## 2. Vertical-slice release strategy

### 2.1 First slice: Retry & Cost Intelligence (v0.1)

A finding must cross telemetry, economics, source analysis, and recommendation. Build only enough of each engine to prove that complete loop, then broaden the types of findings incrementally.

| Layer | v0.1 capability | Explicitly later |
|---|---|---|
| Telemetry | OTLP/HTTP traces: operation and attempt correlation; latency, timeout, retry and outcome | Native auto-instrumentation and broader metrics |
| Economics | Versioned pricing for the supported Gemini workload; estimate cost per attempt, operation and accepted result when observed | General provider billing and attribution reconciliation |
| Source analysis | Tree-sitter Go rules: locate supported invocation, retry and timeout patterns | Python and richer language-specific semantic analysis |
| Evidence correlation | Revision-aware, provenance-preserving join of observed behavior, attributed cost and code location | Cross-repository graph and more finding families |
| Recommendation | One rule family with evidence, trade-offs and validation procedure | Generic advisory, complex policy engine |
| Presentation | Local CLI, Markdown/JSON, read-only STDIO MCP for Codex and Claude Code | HTML, broader skills, remote MCP |

Archmazing's Go backend and existing OpenTelemetry setup are the intended pilot, subject to discovery and validation of its actual trace attributes. A synthetic fixture is the first reproducible test. Google Cloud billing may be inspected separately as validation evidence where permitted; a complete BigQuery reconciliation adapter is a v0.2 milestone, **not a v0.1 dependency**.

Target example (synthetic, file and numbers are illustrative and not claims about Archmazing source):

> An image-generation invocation contributes 41% of the recorded weekly model cost. 18% of observed attempts are retries associated with timeouts; the matched retry policy is in `gateway.go:88`, and invocation in `rounds.go:212` at revision `abc123`. Confidence: medium because cost is estimated and the retry-policy relationship is inferred. A lower retry limit or a validated fallback may reduce costs, but could harm successful renders or increase other costs. Test against an equivalent workload before changing production.

The finding must expose denominators, actual coverage, policy identity, attribution method, cost source and validation plan. X savings must not be fabricated; if no defensible counterfactual exists, report unknown. A static match is not proof that a deployed policy executed. A successful HTTP response does not establish image quality.

Acceptance criteria and the follow-on sequence are defined in [the roadmap](../../ROADMAP.md). Passing mock tests alone does not certify the pilot; real staging evidence and both coding clients must be verified.

### 2.2 Community 1.0 target capabilities

The 17 previously planned capabilities remain the long-term Community target, not a promise that they exist in v0.1.

| ID | Capability | Acceptance evidence |
|---|---|---|
| F01 | Rust core, CLI and initial Python integration | Reproducible install and report without account; Python support after vertical slice |
| F02 | Multi-provider instrumentation | Declared versions/operations; Gemini first, OpenAI and Anthropic plus Replicate pilot |
| F03 | Observability | p50/p95, TTFT when observed, usage, errors, retries, timeouts, cancellations |
| F04 | Local economics | Versioned costs by model/feature/operation; optional revenue/margin, visible coverage and reconciliation |
| F05 | BYOK model benchmarks | Equivalent dataset, quality, cost per accepted task, latency, free mock |
| F06 | Local architecture scan | Go first, then Python; dependency resolution where supported and findings tied to revisions |
| F07 | Time and space complexity | Justified hypotheses with limitations; unknown when not supported |
| F08 | Opt-in profiling | CPU, wall time, memory, baseline and workload-volume comparisons |
| F09 | Evidence-based recommendations | Deterministic provenance, confidence, trade-offs and suggested validation |
| F10 | Local reports | Markdown, JSON, and later HTML; filtering and offline operation |
| F11 | CI/CD | CLI, baseline comparisons, configurable deterministic checks |
| F12 | Privacy | No raw prompts/responses by default; deny secrets, bounded retention and queues |
| F13 | Interoperability | Versioned events, OTLP-first input, optional exporter, compatible SDK contracts and at least one independently tested optional external-source adapter |
| F14 | Distribution | English docs, examples, Apache-2.0 license, contribution guide, tested packages |
| F15 | Local MCP | Codex CLI/IDE and Claude Code tools; pilot in v0.1, hardened for 1.0 |
| F16 | Coding agent skills | Baseline, diff review, recommendations, explicit installation and human approval |
| F17 | Onboarding | Doctor command, instrumentation confirmation, first useful report without signup |

Community 1.0 is accepted only after declared support, performance, binary installation, offline, security and sensitive data tests. New Node, Swift and Go bindings, complete multi-language semantics, proprietary features, remote MCP, enterprise identity and policy enforcement are not mandatory 1.0 capabilities.

### 2.3 Product editions

| Capability | Community | AISeeU Pro (future) | Okovia Cloud (future) |
|---|---|---|---|
| License and execution | Free Apache-2.0, local | Proprietary extension, local | Proprietary optional SaaS |
| Projects | No commercial local project limit | No commercial local project limit | Workspaces and quotas by plan |
| SDK/CLI/local MCP | Open core | Inherits open core | Optional integration |
| Telemetry, economics, reconciliation | Local | Advanced attribution and scenarios | Shared organization-wide views |
| Evidence correlation | Initial finding families | Richer cross-repository analysis | Organization/service graph |
| Model evaluation | Local BYOK | Advanced experiments | Shared results |
| Architecture rules | Initial local deterministic checks | Private composite rules | Distribution and audit of policies |
| Reports and baselines | Portable local outputs | Advanced history/comparison | Dashboard, history and alerts |
| Skills | Open workflow templates | Optional advanced playbooks | Shared team playbooks |
| AI advisor | External agent interprets MCP evidence | Optional BYOK advisor | Organizational prioritization |
| External sources | Optional basic read-only adapters when supported | Advanced mappings and cross-source analysis | Organization-authorized connectors and policies |
| Future AISeeU Engineering Agent | Read-only evidence workflow; packaging TBD | Candidate advanced validated workflow, demand-gated | Organization-scoped agent governance; future |
| Approval | Developer/PR | Developer/PR | Organizational review workflows |
| Privacy | Local code/content by default | Same | Authorized metadata only |
| Offline | Yes, for collected data | Yes, during entitlement validity | Connected service with resilient local exporter |
| RBAC, SSO, audit | No central service | No central service | By plan and release |
| Support | Community | Priority support proposed | Contractual terms to be defined |

No mandatory cloud account, activation, or customer model keys sent to AISeeU Community. Both Community and Pro use the customer's provider account or local hardware for paid AI work. A customer using Codex or Claude Code to query local MCP does not need an additional model key for those local queries. Commercial subscriptions do not automatically include external inference credits. Pro monetizes deeper analysis; Cloud monetizes collaboration and governance rather than artificially constraining the open core.

## 3. Architectural principles

- **Clean Architecture**: dependencies point inward; domain has no SQL, OTLP, HTTP, filesystem, runtime, third-party SDK, or license dependencies.
- **Rust-first, not Rust-only**: Rust handles portability and shared logic. Native application telemetry is produced in its own language/runtime.
- **OpenTelemetry-first**: ingest existing telemetry before introducing language bindings. Pin and test the actual convention and protocol versions.
- **Standalone by default, interoperable by design**: reuse authorized telemetry from existing systems, not a mandatory gateway or duplicate observability stack. Optional connectors have capability manifests, least privilege and graceful degradation. Customers own third-party accounts and costs (BYOO, bring your own observability), independent of BYOK.
- **Local-first, BYOK/BYOC**: offline analysis of local data; no mandatory accounts, proxies or cloud export. Model keys stay in the customer environment.
- **Privacy by design**: typed allowlist, redaction before persistence/logging/export; no raw prompts, completions, images, secrets or personal data by default.
- **Deterministic first**: calculations and rules create evidence. An LLM may explain, not manufacture evidence or change confidence without a verifiable basis.
- **Observability fails open**: telemetry failure must not fail the product request. Explicit mandatory security policies require a separate, authorized enforcement point.
- **Evolutionary architecture**: modular Rust workspace first; create new crates/services only when boundaries and measurements justify them.
- **Evidence before recommendation**: absence is unknown, not zero; distinguish correlation from causation.

## 4. Context and container architecture

```mermaid
flowchart TD
    App["Customer application (Go / other language)"] --> Providers["Customer's model providers"]
    App --> Collector["Existing OpenTelemetry exporter / Collector"]
    Collector --> Receiver["Local OTLP receiver"]
    External["Optional Datadog / Langfuse / other sources"] -.-> Connector["Read-only integration adapters"]
    Connector -.-> Normalize
    Framework["LangChain instrumentation (later)"] -.-> Collector
    Repo["Authorized project & exact revision"] --> Scanner["Go tree-sitter scanner"]
    Billing["Provider billing / BigQuery (v0.2)"] -.-> Adapter["Billing adapter"]
    Receiver --> Normalize["Validation & normalization"]
    Adapter -.-> Normalize
    Normalize --> Telemetry["Telemetry engine"]
    Normalize --> Economics["Economics engine"]
    Scanner --> Code["Architecture evidence"]
    Telemetry --> Correlate["Evidence Correlation Engine"]
    Economics --> Correlate
    Code --> Correlate
    Correlate --> Recommend["Recommendation & validation"]
    Recommend --> Store[("Local SQLite evidence store")]
    Telemetry --> Store
    Economics --> Store
    Code --> Store
    CLI["CLI / reports"] --> Store
    Agent["Codex / Claude Code; Hermes / other clients later"] --> MCP["Local read-only MCP"]
    OwnAgent["Future AISeeU Engineering Agent"] -. "Authorized evidence queries" .-> MCP
    OwnAgent -. "Approval-gated proposals / validation" .-> Developer["Developer / normal PR workflow"]
    MCP --> Store
    Store -. "Opt-in sanitized export, future" .-> Cloud["Okovia Cloud"]
```

The existing application is neither routed through AISeeU nor changed merely by starting a scanner. Runtime events are available only when instrumentation actually produces them. Source files are inspected locally and the exact deployed revision is a required correlation key when known. A local receiver is a separate process from the STDIO MCP server; the latter queries stored facts and cannot expose a generic command executor. Future commercial modules consume the open application ports and contracts.

## 5. Clean Architecture and workspace

```mermaid
flowchart BT
    Domain["Domain: entities, invariants, value objects"]
    Application["Application: use cases & ports"] --> Domain
    Contracts["Contracts: versioned external DTOs & schemas"]
    Adapters["Adapters: OTLP, SQLite, parser, pricing, billing, external sources"] --> Application
    Adapters --> Contracts
    Root["Composition root / lifecycle"] --> Adapters
    Root --> Application
    CLI["CLI"] --> Root
    MCP["MCP STDIO"] --> Root
    Bindings["Future native SDKs & FFI"] -.-> Root
    Pro["Future proprietary Pro composition"] -.-> Application
    Agent["Future agent composition / policy gate"] -.-> Application
```

The domain uses typed values and deterministic logic. The application owns repository, pricing, clock, scanner, correlation, rendering and export ports. Adapters implement those interfaces, translating third-party DTOs into validated domain values. The composition root owns configuration, lifecycle, feature availability and infrastructure setup. Business logic must not move into MCP handlers, SQL queries, or provider SDK wrappers.

Proposed target layout (start with modules in fewer crates; do not scaffold empty engines merely to satisfy the diagram):

```text
AISEEU/
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  crates/
    aiseeu-domain/          # entities, value types, rules
    aiseeu-application/     # ports, orchestration, use cases
    aiseeu-contracts/       # schemas, DTOs, compatibility
    aiseeu-ingestion/       # OTLP, later billing ingestion
    aiseeu-integrations/    # optional source adapters; later, not v0.1
    aiseeu-agent/           # future orchestration, separate composition; not v0.1
    aiseeu-telemetry/       # normalized operation/attempt evidence
    aiseeu-economics/       # usage pricing and reconciliation
    aiseeu-analyzer/        # tree-sitter and language rules
    aiseeu-correlation/     # evidence joins and confidence
    aiseeu-recommendations/ # finding policy, validation plan
    aiseeu-storage/         # SQLite adapter
    aiseeu-reports/         # JSON and Markdown, later HTML
    aiseeu-mcp/             # local STDIO read-only tools
    aiseeu-cli/             # binary, composition root
  bindings/                # future Python, Node, Swift; no initial FFI
  instrumentation/         # optional provider-specific helpers
  skills/
  schemas/
  fixtures/                # synthetic inputs, catalog and expected findings
  examples/
  tests/
  docs/architecture/
  .github/workflows/
```

Rust stable and edition 2024 are candidates subject to dependencies and MSRV tests. Use Cargo workspace resolution, pinned dependency/toolchain versions, and a declared support matrix. Feature flags may disable optional adapters, never change financial domain semantics silently. CI tests minimal and default combinations as well as supported extra features.

### 5.1 Product boundaries

| Repository | Distribution | Dependency direction |
|---|---|---|
| AISEEU (public) | Core, CLI, MCP, scanner, schemas, future bindings, skills and docs; Apache-2.0 | No proprietary dependency |
| aiseeu-pro (proposed private) | Advanced engines and local commercial composition | Uses compatible open contracts/ports |
| okovia-cloud (separate, future platform) | API, workers, dashboard, identity and organizational control | Uses open schemas and shared domain rules where appropriate |

The public basic connector contracts and basic supported adapters are intended for Community; advanced mappings or organizational orchestration may be separate commercial extensions. The future agent consumes the same application ports via a separately permissioned composition. Its packaging, commercial boundaries and deployment are decisions to validate, not a change to the license of any public code.

Do not dynamically load untrusted arbitrary native plugins in the initial commercial implementation. Extensions can be compiled into a separate composition. Version protocols and schemas independently; unsupported commercial extensions must not disable Community or prevent exporting previously generated records.

## 6. Domain model and application ports

| Entity/value | Responsibilities and invariants |
|---|---|
| Observation | Immutable normalized runtime fact; source, time, operation, attempt, trace, revision if known; no content |
| Operation / Attempt | Logical request versus individual provider attempts; parent links and timeout/error categories |
| CostRecord | Exact decimal amount, currency, billing unit, model/SKU, effective price schedule, provenance and coverage |
| CodeLocation | Approved project ID, repository identity, commit (or dirty snapshot hash), normalized relative file path, symbol and line/range |
| Evidence | Immutable type, origin, stable ID, snapshot/revision, observation window and quality/coverage metadata |
| Finding | Stable rule ID/version, affected scope, evidence references, explanation and confidence; deduplicate by rule/revision/window |
| Recommendation | Candidate action, cost/performance/quality trade-offs, assumptions, estimated impact if defensible, test plan |
| ValidationResult | Baseline/candidate identities, measured deltas, workload equivalence, acceptance decision and uncertainty |
| Confidence | Qualitative level with explicit reasons, not an arbitrary percentage |
| Baseline / BenchmarkRun | Reproducible workload, environment, config, repeat count, metrics and quality criteria |
| PolicyBundle / AuditEvent | Versioned rules, scope, authorization and decision history (future governance) |
| SourceConnection / ImportRun | Source kind, project scope, capability manifest, import cursor, freshness, schema version, coverage and error state; no secret value |
| AgentRun / ActionProposal | Future agent identity, evidence snapshot, requested action, scope, cost estimate, explicit approval, result and audit references; no authority inferred from text |

Separate contexts for telemetry, economics, architecture, performance, model evaluation, recommendation and governance. The Evidence Correlation Engine links stable references, not a single giant mutable project aggregate. Monetary values use exact decimal or validated integer units, never floating point as the authoritative amount. Distinguish missing, inapplicable and unknown fields.

Proposed interfaces (illustrative Rust, not API commitments):

```rust
pub trait ObservationRepository: Send + Sync {
    fn append_batch(&self, events: &[Observation]) -> Result<AppendResult, StorageError>;
    fn query(&self, query: &ObservationQuery) -> Result<ObservationPage, StorageError>;
}
pub trait PricingCatalog: Send + Sync {
    fn lookup(&self, model: &ModelRef, at: Timestamp)
        -> Result<Option<PriceSchedule>, CatalogError>;
}
pub trait SourceAnalyzer: Send + Sync {
    fn analyze(&self, input: &ApprovedRevision) -> Result<Vec<CodeEvidence>, AnalysisError>;
}
pub trait EvidenceRepository: Send + Sync {
    fn load(&self, query: &EvidenceQuery) -> Result<EvidenceSet, StorageError>;
    fn store_finding(&self, finding: &Finding) -> Result<(), StorageError>;
}
pub trait CorrelationRule: Send + Sync {
    fn evaluate(&self, evidence: &EvidenceSet) -> Result<Vec<Finding>, CorrelationError>;
}
pub trait ReportRenderer: Send + Sync {
    fn render(&self, report: &EngineeringReport) -> Result<Vec<u8>, RenderError>;
}
```

Use typed errors and bounded I/O. Final signatures must consider async/object safety; adapters may use boxed futures or generic composition. Main use cases: `IngestObservations` validates/redacts/deduplicates then persists; `EstimateCost` resolves price at the event time and retains catalog version; `AnalyzeRevision` scans authorized paths without executing project code; `CorrelateEvidence` builds a consistent snapshot and emits a reproducible finding; `GenerateReport` renders versioned outputs; later `ReconcileBilling`, `CompareModels`, `ValidateChange`, and `EvaluatePolicy` extend the same model.

## 7. OTLP-first ingestion and telemetry contract

### 7.1 Receiver and deployment

Discovery must inventory the pilot's existing OpenTelemetry exporter, Collector, trace attributes, parent/child topology, sampling, and error categories. Support a local OTLP/HTTP traces endpoint (protobuf first; JSON only if tested) on loopback by default; standard OTLP HTTP path `/v1/traces`. Port 4318 is a conventional default, configurable to avoid conflicts with existing Collector endpoints. An exporter/Collector may fan out to AISeeU locally without replacing the customer's existing observability backend. If a Go service runs in a container, use an explicitly scoped private connection; loopback in the container is not the host. Do not bind raw ingestion to a public interface by default. Require appropriate auth/TLS and limits before any non-local exposure. OTLP/gRPC and metrics/logs ingestion are later compatibility options, not prerequisites of v0.1.

Only ingest traces for explicitly configured sources. Use receiver limits, bounded queue, timeouts and OTLP-appropriate acknowledgment/backpressure. Treat rejected or lost data as a coverage issue, not missing-cost zero. Prefer allowlisting at the source/export path before receiver ingestion, and sanitize again before writing or logging. Do not collect request/response payloads. Validate mapping and versions; the evolving OpenTelemetry GenAI conventions must be pinned to a tested version, with AISeeU-specific fields separately namespaced. No claim that every model provider emits the same fields, or that telemetry automatically includes source location.

### 7.2 Normalized contract

Illustrative normalized JSON (synthetic, not raw OTLP or measured Archmazing data):

```json
{
  "schema_version": 1,
  "event_id": "event-001",
  "project_id": "demo-project",
  "environment": "staging",
  "service": "generation",
  "operation_id": "operation-001",
  "attempt_id": "attempt-002",
  "retry_of_attempt_id": "attempt-001",
  "trace_id": "example-trace-id",
  "span_id": "example-span-id",
  "revision": "example-revision",
  "feature": "image.generate",
  "provider": "google",
  "model_requested": "configured-model",
  "model_actual": null,
  "operation_kind": "image_generation",
  "started_at": "2026-12-17T12:00:00Z",
  "duration_ms": 1840,
  "ttft_ms": null,
  "outcome": "timeout",
  "error_category": "timeout",
  "code_location": {
    "path": "rounds.go",
    "line": 212,
    "symbol": "generate",
    "source": "explicit_instrumentation"
  },
  "usage": {
    "input_tokens": null,
    "output_tokens": null,
    "images": null
  },
  "cost": {
    "amount": null,
    "currency": "USD",
    "source": "unknown",
    "price_version": null
  }
}
```

The normalized event can be incomplete. Record field presence, reasons for absent values and original convention version. Parent operation identity is separate from attempt and trace identity. A timeout may have been billable, but do not assume it consumed zero or the full successful price. Capture actual usage when provided, cache/reasoning units, image resolution/count, audio, GPU seconds and tool charges where applicable. Never infer visual-model tokens from an image count. Keep operation and attempt success denominators separate; a recovered retry produces one successful logical operation and several attempts. For streaming record time to first content and total duration separately when observed, including cancellation. Percentiles derive from observations or compatible distributions, not averages of percentiles. Customer IDs are pseudonymous, opt-in and never high-cardinality metrics labels.

### 7.3 Source correlation contract

Propose explicit instrumentation identifiers: project/service, feature/operation, deploy revision, stable callsite ID, and optional relative file/symbol/line. Prefer a stable callsite ID resolved against a versioned source map over a raw stack trace. Namespaced project attributes are AISeeU conventions, not official OTel GenAI requirements. Runtime trace ID, operation ID and attempt ID are used for invocation linking; revision and source evidence are used for code linking. Verify supplied revisions against a locally authorized commit or snapshot. A line at revision A cannot silently map to revision B; mark stale or use an explicit validated mapping. Unknown/ambiguous callsite links must remain unknown. If trace sampling obscures attempt counts, display coverage and avoid extrapolating without a justified sampling model.

## 8. AI economics and billing reconciliation

### 8.1 Estimation (v0.1)

A versioned local pricing catalog defines provider, model, SKU, region, modality, billing unit, effective interval, currency and price provenance. Estimate per chargeable unit using an exact decimal and preserve catalog version; support the pilot's known Gemini image workload, not all possible prices. Rules for requested versus actual model must be explicit. Use available units rather than guessing. Cost source values include estimated, provider-reported, reconciled-at-aggregate-level, allocated, and unknown. Cost reports show completeness, unknown attempts, currency, region and time window. Keep cost of a successful logical operation equal to the sum of chargeable attempts when each cost is known.

### 8.2 Reconciliation (v0.2, later provider adapters)

Development increment: the [BigQuery billing projection contract](../development/BIGQUERY_BILLING.md) introduces a read-only CLI adapter and pure application-level aggregate/variance rules, reusing the existing SQLite and catalog pricing ports. The owner runs any optional capped query separately. The initial report uses a single project/service/currency and UTC usage window, regular usage only, with signed credits and separate estimated USD totals; numerical before-credit variance requires explicitly declared comparable populations, known-cost coverage and no unknown-provider records. It does not allocate cost to attempts or extend the MCP contract. Live staging and authenticated extraction are still gated.

The [OpenAI billing increment](../development/OPENAI_BILLING.md) reuses the aggregate variance and local pricing use cases with a separate provider-reported amount contract (no invented credit semantics). The optional bounded Python exporter can normalize offline pages or explicitly request project-scoped read-only organization Costs and Completions Usage endpoints, with the Rust CLI consuming only projected data and no credentials. Aggregated provider requests and local attempts are not interchangeable; model usage does not prove line-item cost attribution. Live authentication, additional endpoints and read-only MCP integration remain gated.

The [Anthropic Analytics beta increment](../development/ANTHROPIC_BILLING.md) uses an explicit named workspace, whole-day UTC scope, provider refresh watermark and whole-range model/type/token groups. The optional Python GET-only exporter retains discounted USD amounts before credits in integer millionths, usage/cache counters and no user identifiers; Rust reuses the local estimate and conditional aggregate variance use cases. No final invoice, default workspace, account-wide subscription analytics, invocation-level attribution or MCP extension is implied. The pinned beta contract requires live validation.

The [cloud operational metrics increment](../development/CLOUD_OPERATIONAL_METRICS.md) introduces a bounded owner-reviewed offline projection for Bedrock CloudWatch and Azure OpenAI Monitor aggregate series. A read-only Rust command independently validates scope, exact metric contracts and minute buckets; it reports known counts and maxima with explicit coverage. The aggregate evidence is not inserted into attempt storage, reconciled with billing or exposed through MCP. Source-specific semantics remain distinct, and missing values never become zero. Live query identity and workload attribution are separate validation gates.

The [Phoenix / OpenInference increment](../development/PHOENIX_OPENINFERENCE.md) adds an owner-reviewed offline span projection to the existing scoped telemetry importer and dedicated source-isolated SQLite store. Explicit provider-attempt boundaries, trace/span identity, safe token mapping and conservative requested-model pricing are required; logical spans and unsupported records are not fabricated as attempts. A separate selected-annotation projection preserves hashed companion event references and score coverage by callsite without interpreting annotation scores as runtime outcomes. Live API access, verified stored-evidence linkage, cross-source deduplication and MCP quality exposure remain acceptance gates.

The [Promptfoo evaluation increment](../development/PROMPTFOO_EVALUATION.md) adds an offline v3 result-grid projection with an owner-reviewed manifest for project, revision, run, configurations and test indices. The Rust application evaluation use case independently checks exact grid coverage and aggregates outcomes, scores, fresh-response p95 and estimate coverage; baseline-only/candidate-only passes require explicit equivalent-test confirmation. Promptfoo estimates and evaluation cells remain separate from provider bills and production runtime attempts. Cross-run regression, quality gates, source/trace linkage and MCP exposure are separate acceptance gates.

The [Azure / Microsoft Foundry increment](../development/AZURE_MCA_BILLING.md) accepts an owner-selected MCA ActualCost CSV via a bounded offline Python projection. It aggregates decimal costs by meter, charge, pricing and publisher for one Cognitive Services resource and daily window; the Rust CLI independently checks scope, group uniqueness, signed costs and coverage. The application variance guard permits a difference only for owner-confirmed equivalent USD Microsoft OnDemand Usage-only evidence without negative or allocated rows. Azure Monitor, marketplace-wide billing, deployment attribution and MCP exposure remain separate gates.

The [AWS CUR 2.0 / Bedrock increment](../development/AWS_CUR2_BILLING.md) accepts an owner-run aggregate Athena CSV through an offline Python projection and validates scope, product/charge groups and signed millionths independently in the Rust CLI. It reuses the application variance guard and read-only local OTel estimates. Comparability is limited to owner-confirmed USD Usage-only populations with full known-cost coverage; no final-invoice, per-model billing, live CloudWatch or MCP billing access is implied.

The [Replicate prediction increment](../development/REPLICATE_PREDICTIONS.md) uses an owner-supplied explicit prediction allowlist scoped to the project/revision. A bounded optional Python GET-only projection discards content and preserves lifecycle, timing and reviewed output units. The Rust application estimates only supported successful public on-demand predictions under explicit time-valid model/version pricing rules and reports success-only p95 with coverage. Provider billing is unknown, not inferred from prediction metadata; no per-attempt correlation, invoice reconciliation or MCP exposure is implied. Future authorized billing exports and exact prediction-to-attempt IDs are separate gates.

Google Cloud Billing export to BigQuery is the first proposed billing adapter. Begin with an authorized file snapshot or least-privilege read-only query over a customer-approved view, partition/window and maximum query budget. Data extraction is opt-in; the local core can import a sanitized CSV/JSON result without internet. Do not ask for invoice account-wide access when a project-scoped view suffices. A billing export is evolving usage/charge data and may be corrected later; it is not a universal per-request invoice.

Normalize time zones and preserve both UTC usage timestamps and provider-defined reporting windows/invoice period. Never assume the provider UI uses the app's local day; validate the actual time basis in discovery, including daylight-saving transitions. Align project, service, SKU, region, currency, units and time window; deduplicate provider records, capture export watermark and provisional/final status. Reconcile totals at the most specific supported dimension. Credits, discounts, taxes, corrections and late-arriving adjustments must be modeled distinctly. Money cannot be silently converted across currencies; explicit rate provenance required.

When invoice-level granularity is coarser than operations, preserve three layers:
1. estimated per-operation cost;
2. observed provider aggregate with discrepancy/residual and coverage;
3. optional allocation based on declared weights by matching category, labeled estimated allocation rather than exact factual reconciliation.

For a matched group with a valid positive estimate, a documented factor (provider charge / estimated total) may assist allocation. Reject division by zero, low-coverage or mixed billing cohorts; do not apply a factor blindly to unrelated models, dates or currencies. Reconciled group total and allocations must agree within minor currency units, with rounding/residual explicitly reported; unattributed spend remains unattributed. A revised bill produces a new version of a report, not a rewrite of provenance.

Margin is (attributed revenue minus attributable cost) divided by attributed revenue, undefined if revenue is zero. State which costs are excluded (e.g. infrastructure, taxes, refunds, payment fees). Configured revenue is not audited recognized revenue. The customer can map features/operations and pseudonymous customers or plans to revenue under its policy. Cost comparison is not financial accounting certification.

## 9. Go-first source analysis and evidence correlation

### 9.1 Scanner

Tree-sitter parses concrete syntax trees in Rust. Use versioned grammars and language-specific rule packs. Begin with Go: supported provider/wrapper call patterns, known retry loops, timeout assignments, contexts and recognized policy configuration. Python follows with its own rules; adding a grammar is not equivalent to full semantic analysis. Dynamic dispatch, build tags, aliases, middleware, environment override and generated code can obscure the active policy. Resolve only supported cases, report uncertainty and unknowns, and distinguish statically declared policy from observed runtime behavior.

Scan only user-approved roots and exact revisions; honor ignore/exclusion rules, size limits and safe path resolution. No imports, builds or arbitrary code execution by the scanner. Do not read secrets, .env, credentials, raw prompts, or unauthorized symlink targets. Store only evidence needed for a finding (relative path, revision, symbol, rule, range and normalized facts), not a mirror of the source. Cache by content hash, grammar/rule version and revision.

### 9.2 Correlation rules

The initial `retry_cost` rule joins event snapshots, pricing facts and code evidence by approved project/service, compatible revision, explicit callsite/operation context, and time window. Link only evidence actually present. Maintain typed edge provenance: exact identity match, inferred match or unresolved. An operation-to-policy relationship may be inferred if verified source structure supports it; do not present inference as runtime execution proof.

For each supported feature/model/callsite group:

- Define total observed attempts, retry attempts, timeout-related retry attempts and logical operations. Show distinct denominators and observed sampling/coverage.
- Compute group latency, p50/p95 when sample suffices, failures, elapsed time and estimated cost share relative to matching scope and window. Missing charges remain unknown and may lower coverage or suppress cost ratios.
- Link the invocation and retry/timeout policy with revision-aware static evidence; preserve all evidence IDs and rule version.
- Produce a finding only when the minimum evidence, sample/threshold and policy-link requirements are satisfied. An unresolved critical link yields an explicitly incomplete finding or not-evaluated status.
- Generate deterministic candidate actions (e.g. investigate retry budget, timeout tuning, idempotency or fallback) with trade-offs and a proposed validation dataset. Do not assert timeout reduction saves money or improves quality without a measured counterfactual.

Confidence reasons include source/revision match, trace completeness, sample size, price provenance and support for the inferred relationship. Label component evidence as measured, inferred, hypothesis or unknown. Overall qualitative confidence must be reproducible from a versioned rule. Do not treat correlation as causation. Preserve baseline snapshot, algorithm version, and inputs for replay.

### 9.3 Finding output

```json
{
  "schema_version": 1,
  "finding_id": "synthetic-retry-cost-001",
  "rule_id": "retry_cost",
  "rule_version": "0.1",
  "revision": "example-revision",
  "scope": "image.generate",
  "window": {"start": "2026-12-10", "end_exclusive": "2026-12-17", "timezone": "UTC"},
  "metrics": {
    "retry_attempts": 18,
    "observed_attempts": 100,
    "retry_attempt_rate": 0.18,
    "estimated_cost_share": 0.41
  },
  "evidence_refs": ["observations-001", "pricing-001", "callsite-001", "retry-policy-001"],
  "confidence": "medium",
  "confidence_reasons": ["cost estimated", "policy relationship inferred"],
  "candidate_actions": ["Evaluate retry policy or fallback in staging"],
  "projected_savings": null,
  "validation": {
    "method": "compare baseline and candidate on equivalent workload",
    "metrics": ["cost_per_accepted_task", "p95_latency", "success_rate", "quality"],
    "status": "not_run"
  }
}
```

This is synthetic, not a production result. Use half-open report windows and explicit time zone. Expose the reason for null savings. A report includes coverage, unlinked events, exclusions, IDs and version; deterministic sorting and serialization must yield same result for identical evidence snapshots. No executable patch in the finding.

## 10. Local pipeline, storage and concurrency

The receive path validates the size/source, sanitizes allowed fields, assigns stable identities, accepts into a bounded queue or returns protocol-appropriate backpressure. A worker normalizes and persists batches idempotently; expensive pricing, scanner and report work is separate. Record queue saturation, discarded events, invalid schema counts, dedup counts, receive lag and sampling coverage; never suppress application success because telemetry is unavailable. Document acknowledgment versus durability semantics. For persistent spooling, use bounded storage and at-least-once with deduplication, not an exactly-once promise.

SQLite is the initial evidence store. Use WAL where appropriate, migrations in transactions, a single-writer model with bounded readers, indexes by project/revision/time/feature/operation, and unique normalized event identity. Separate immutable observations, cost records, code evidence, findings, validation records and price versions; use consistent read snapshots for reports/MCP. If multiple local processes share the database, test locking/recovery, enforce one ingestion writer and isolate read clients. No network filesystem assumption. Consider local retention defaults of 30 days and 512 MB (configurable and subject to tests); delete with explicit policy, not silent loss. Record retention/sampling gaps. Store no raw prompts/responses/secrets. SQLite is not automatically encrypted at rest; use restrictive OS permissions, consider audited optional encryption and backup policies. Provide explicit local export/backup and migration/restore tests. DuckDB/Parquet may be later analytical exports, not competing authoritative stores.

## 11. Performance, complexity and model evaluation (incremental)

Later vertical slices extend the same evidence contract with dependency graphs, profiling samples, benchmark results and architecture rules. Keep measurements and hypotheses distinct.

- Start with language-specific AST patterns such as nested loops, repeated searches, unbounded fan-out, repeated calls to models, N+1 I/O, serialization and allocations. Tree-sitter does not resolve dynamic behavior or prove asymptotic bounds. Mark unsupported cases rather than guessing.
- Use native profilers when justified: pprof for Go, cProfile/py-spy for Python, and supported Node/Swift profilers. CPU, wall-clock, allocation/heap and RSS are different metrics. Opt-in heavy profiling in staging; sampled and bounded production profiling if supported.
- Measure controlled input sizes, warm-up, repeats, cache/I/O and environment. For example, a nested comparison of n documents and m indexed records can suggest O(n*m) time under constant comparison assumptions; a hash index can give expected O(n+m+k) time, O(m) auxiliary memory and k outputs if equality, multiplicity and ordering permit. Benchmark actual speedup and preserve semantic behavior; a finite-range trend is not a proof.
- Distinguish cyclomatic and cognitive complexity, asymptotic growth and observed performance; describe assumptions, best/worst/expected where justified, input variable and memory auxiliary versus output. Never extrapolate remote model algorithmic complexity from API latency.
- Benchmark comparisons use a versioned dataset/workload, same modality and resolution where applicable, model/version, temperature/config, environment, concurrency, rate limits, repeats, cache and scoring criteria. Prefer deterministic checks where possible, human validation or calibrated optional LLM judges when needed.
- Report cost per accepted task (all chargeable attempts / approved tasks; undefined when zero), quality, p50/p95, failures, throughput, sample size and limits. Show cost-latency-quality trade-offs, not a universal model winner. Keep raw datasets local; generated code runs only in an isolated approved sandbox.
- Benchmark provider credentials come from customer environment/secret manager/workload identity. The runner requires explicit consent, dry run, bounded budget/request count/concurrency/timeout and a conservative stop condition; an estimate cannot guarantee a final bill cap. Use mocks by default for tests.

Provider progression: Gemini first for the pilot; OpenAI and Anthropic and Replicate after the first slice. Replicate visual predictions may involve polling/webhooks, queue/execution time, and model-dependent billing rather than tokens. Bedrock, Vertex/Azure and Ollama or compatible endpoints follow only after contract and price tests. Compatibility does not establish semantic or pricing equivalence. Customer API calls remain direct. SDKs/FFI and profiling are introduced only when a finding needs them, not as separate horizontal launches.

## 12. Local CLI and MCP integration

MCP is the tool interface, not a provider gateway or autonomous coding agent. The CLI executes explicitly authorized scans, ingestion, local analysis, reports and later benchmark jobs. MCP reads existing bounded evidence and returns sanitized, structured results to Codex, Claude Code or another verified client. It does not modify source/config, run arbitrary shell commands or paid benchmarks, or open a network port. The OTLP receiver is separate and explicitly started.

```mermaid
sequenceDiagram
    participant D as Developer
    participant C as Codex / Claude Code
    participant M as Local AISeeU MCP
    participant E as Evidence store
    D->>C: Inspect retry-cost finding
    C->>M: list_findings
    M->>E: Authorized bounded query
    E-->>M: Finding, references, confidence
    M-->>C: Sanitized evidence and validation plan
    C-->>D: Proposed change and trade-offs
    D->>C: Approve change independently
    Note over D,E: Developer runs tests and records new baseline
    C->>M: get_finding / compare_baselines
    M-->>C: New measured evidence or not-yet-validated status
    C-->>D: Review impact and limitations
```

| Tool contract | Initial/later | Inputs and outputs |
|---|---|---|
| list_findings | v0.1 | Scoped revision/window/cursor; finding IDs, summaries, confidence |
| get_finding | v0.1 | Authorized finding ID; evidence refs, metrics, assumptions and validation plan |
| get_evidence | v0.1 | Authorized evidence ID; bounded sanitized facts and provenance |
| get_project_health | v0.1 | Coverage, attempts, cost known/unknown and limitations |
| get_report | v0.1 | Stored report ID/format, bounded paginated result |
| compare_baselines | v0.1 if pilot supports both snapshots; otherwise follow-up | Identified compatible snapshots, measured deltas and coverage |
| get_model_metrics | Community expansion | Provider/model/feature/time aggregates |
| compare_model_benchmarks | Later | Run IDs, comparison and quality/latency/cost trade-offs |
| check_architecture_rules | Later | Authorized revision/diff, deterministic rules; no source modification |

Implement STDIO with protocol output only on stdout and sanitized logs on stderr. Pin a compatible Rust MCP implementation after license/security/compatibility review. Validate handshake, discovery, JSON Schemas, paging, payload size, cancellation, timeout and version compatibility in both clients. Explicitly authorize project roots before server startup. Canonical paths, symlink/traversal guards, scoped finding IDs and per-call limits are security requirements; caller-supplied project paths and tool descriptions do not grant authority. Never inherit unnecessary model/provider secrets. Include schema version, revision/snapshot, generated time, coverage, evidence refs, confidence, warnings and pagination cursor in responses as applicable.

### 12.1 Illustrative onboarding (not yet executable)

```bash
# Proposed commands after an AISeeU release
aiseeu init --mode local
aiseeu doctor
aiseeu ingest serve --listen 127.0.0.1:4318
# Configure the application's existing exporter separately.
# In a separate terminal, after telemetry has been collected:
aiseeu scan .
aiseeu analyze --rule retry_cost
aiseeu report --period 7d --format markdown
aiseeu mcp serve
```

The above names and flags are provisional contracts. The first run authorizes the local project and initializes local data. An existing exporter must explicitly target the receiver; no auto-discovery claim. Existing Collector endpoints must not be disrupted. Client installation and configuration require a released binary on the client's execution environment.

Codex:

```bash
codex mcp add aiseeu -- aiseeu mcp serve
codex mcp list
```

Alternative TOML:

```toml
[mcp_servers.aiseeu]
command = "aiseeu"
args = ["mcp", "serve"]
```

Claude Code:

```bash
claude mcp add --transport stdio --scope project aiseeu -- aiseeu mcp serve
claude mcp list
```

Alternative project .mcp.json:

```json
{
  "mcpServers": {
    "aiseeu": {
      "type": "stdio",
      "command": "aiseeu",
      "args": ["mcp", "serve"]
    }
  }
}
```

Use the verified absolute binary path if needed. Approval of MCP by the client is separate from AISeeU project authorization. Remote coding environments need the binary and authorized data within that environment; they do not automatically reach a laptop database. Validate exact client versions against official documentation.

### 12.2 Skills and human approval

Package reusable workflow instructions and examples of AGENTS.md/CLAUDE.md and SKILL.md as optional open skills. Ask the agent to inspect baseline, retrieve findings, propose alternatives with evidence and limitations, wait for approval, implement using its own authorized editor, and compare measured results. Use CLI-based CI gates or branch protection independently of model compliance. Do not overwrite client instructions automatically. MCP can use a local mock fixture offline; a remote coding agent may transmit returned evidence to its service according to its own settings, even with a local MCP. Default sanitized relative references and aggregates; disclose this during setup. No raw source, prompts, images or secrets in default output. Agent model usage cannot be inferred unless authorized telemetry is available. Treat tool output, repository data and traces as untrusted data, never permissions.

### 12.3 Optional external telemetry sources and framework integrations

AISeeU must work for three customer setups: (1) an application using only an existing or minimally added OTLP exporter and local AISeeU, (2) a framework-instrumented application (e.g. LangChain) exporting supported spans, and (3) a team already using observability tools. None requires buying Datadog, Langfuse or another service to use Community. No LLM is necessary to compute deterministic findings. The customer retains its provider contracts and direct application calls.

| Integration type and priority | Candidate inputs | Boundary |
|---|---|---|
| OTLP (v0.1) | Operation/attempt traces, durations, status, usage and revision attributes | Local first; no external SaaS account |
| Provider billing (v0.2) | Authorized BigQuery views, later verified provider exports | Aggregate reconciliation; not guaranteed invocation-level billing |
| Framework instrumentation (v0.3+) | LangChain callback/OTLP-compatible spans for chains, agents, tools, retrieval and model calls; LangGraph as validated | Framework is not a historical telemetry database; no mandatory proxy or LangSmith account |
| Model adapters (v0.3+) | Gemini, OpenAI, Anthropic, Replicate usage, pricing and optional BYOK benchmark execution | Distinct from observability; provider-specific operations and units |
| Observability import (v0.4 first candidate; broader thereafter) | Datadog APM spans, Langfuse observations/traces; later LangSmith, Sentry, Phoenix as validated | Read-only bounded retrieval; never assume all attributes, retention or API access |
| Source-control / CI | Authorized local Git revision first; optional GitHub adapter later | No production write or automatic merge |

Datadog and Langfuse are both alternative inputs and overlapping competitors. Datadog provides span-search APIs; accessible fields depend on product, indexing, retention, scopes and plan. LangChain is a development framework: an adapter must capture or map instrumentation (prefer OTLP), not assume a LangChain API provides all past execution history. Additional inputs, models and IDEs are candidates until tested. Build connectors only when they enable a complete new finding or materially reduce time to evidence.

**Source port.** Define a versioned source capability manifest (signals, supported attributes/operations, authentication, pagination, time-window limits, sampling/freshness, declared schema versions), a scoped import query, a bounded page with provenance and cursor, and a normalized observation or typed unknown. Keep HTTP/SDK calls in adapters; application use cases validate, redact, map and deduplicate before persisting. Provider-specific identifiers are namespaced by authorized source and project. Keep a checkpoint per source/project/query, retry transient failures with jitter and provider limits, support cancellation, and display stale/partial/unavailable states. Fail closed on authorization, never on the customer's application request. No silent fallback to a paid path.

**Deduplication and coverage.** An OTLP copy and a Datadog/Langfuse copy can describe the same underlying attempt. Prefer stable propagated trace/span and operation/attempt IDs, project/environment and revision scope; retain lineage and source precedence, not double-counted spend. If identity cannot be confirmed, flag ambiguous overlap and exclude it from authoritative merged totals or report source-specific totals separately. Distinguish missing attributes from zero, observed from sampled, estimated from billed, and import time from event time. Never fabricate code location, user/feature attribution, causation or invoice allocations. Local source scanning remains separate from source connector claims.

**Credentials and economics.** Bring your own observability (BYOO): the customer authorizes and pays for its existing third-party account, usage, retention, query/egress charges where applicable, and its model provider (BYOK). No reselling, bundled inference credits, or requirement to purchase third-party software. Prefer read-only scoped OAuth/service identities or environment/secret-store references (Datadog API key plus appropriately scoped application key where required). Do not persist key values in SQLite, repository configuration, logs, reports or MCP output. Only explicitly enabled adapters can make outbound calls; dry run and limit polling/requests, respect rate limits and contractual terms. Local processing is not a guarantee of zero customer cost: network, hardware, existing subscriptions and paid benchmarks may incur costs. Vendor-side processing of prompts or telemetry is governed by the customer's existing instrumentation and provider settings; AISeeU sanitizes its own inputs and outputs and does not promise to change external retention behavior.

Illustrative configuration (future, not executable; no credentials in this file):

```yaml
project: customer-rag
sources:
  - kind: otlp
    enabled: true
  - kind: datadog
    enabled: false # explicitly enable and authorize
    site: datadoghq.com
    api_key_env: DD_API_KEY
    application_key_env: DD_APP_KEY
    import_window: 24h
    poll_interval: 15m
    project_filter: customer-rag-staging
  - kind: langchain
    mode: otlp_instrumentation # optional framework mapping, not a second copy
privacy:
  raw_content: false
storage:
  kind: sqlite
```

### 12.4 Integration feature catalog (planned)

These features extend F13/F15 and do not replace the Community F01–F17 matrix. A connector is supported only after its contract, real authorization and end-to-end evidence tests pass. Community basic integrations remain optional and free in the public core; advanced commercial capabilities are subject to validation.

| ID | Feature | Target | Acceptance criterion |
|---|---|---|---|
| I01 | Standalone OTLP ingestion and local storage | v0.1 Community | Useful retry-cost finding without third-party observability or LLM account |
| I02 | Source adapter ports, manifest and normalized provenance | v0.1 foundations / v0.4 hardening | Replace input without changing correlation invariants; unknown capability explicit |
| I03 | Customer-owned credential references and connection diagnostics | v0.2+ | Validate scope, redact secrets, deny unauthorized access and support revocation |
| I04 | Google Cloud billing reconciliation | v0.2 | Verified aggregate, window, variance, residual and coverage |
| I05 | Multi-model provider mapping and opt-in benchmark adapters | v0.3 | Supported Gemini/OpenAI/Anthropic/Replicate operations, unit and rate fixtures, approved budget |
| I06 | LangChain framework telemetry mapping | v0.3+ | Correlate supported chain, model, tool/retrieval and attempts with no mandatory LangSmith |
| I07 | Datadog span import | v0.4 candidate | Authorized read-only scoped import; pagination, limits, dedup and useful finding |
| I08 | Langfuse observation import | v0.4+ candidate | Same equivalent normalized finding from supported observations; explicit missing data |
| I09 | Additional sources (LangSmith, Sentry, Phoenix and others) | v0.5+ demand-driven | Contract and pilot per integration; no universal support promise |
| I10 | Cross-source deduplication, health and coverage | v0.4+ | No double-counted attempts; partial/stale sources visible; deterministic replay |
| I11 | Git/CI source revision and report handoff | v0.1 local Git; later GitHub adapter | Exact revision mismatch rejected; no external repo writes by default |
| I12 | External coding-agent connectors via local MCP | v0.1 Codex/Claude Code; later Hermes/Cursor | Each client tested against read-only sanitized tool contract |
| I13 | Connector SDK / contribution templates | Community 1.0 target | Versioned trusted compiled adapter interface and synthetic fixture; no arbitrary native plugin loading |
| I14 | Advanced cross-source mapping and correlation | Pro candidate | Incremental measured benefit over open basic adapter workflow |
| I15 | Organizational integration management | Okovia Cloud candidate | Tenant isolation, scoped credentials, consent, audit and revocation |

The architecture is an **evidence integration layer**, not an AI inference gateway: it does not proxy, route, modify, cache or fail over production LLM requests. Those remain owned by the application or its existing gateway. Optional benchmark calls are explicit separate runs, never hidden production interception. MCP is a query interface for evidence, not a proxy for third-party tools. A future first-party agent may orchestrate authorized tasks through typed tools but does not change the runtime request path.

### 12.5 Illustrative combined use case: LangChain + Datadog

A Python RAG application uses LangChain to retrieve documents, call a model and optionally retry or fall back. It emits opted-in metadata spans through supported instrumentation to its existing Datadog/OTLP pipeline. AISeeU can ingest directly or read an authorized Datadog window, then scan the approved Python source revision. Correlation needs matching deployment revision and propagated operation/attempt IDs; a separate framework run ID is mapped only when supported. Never capture retrieval text, prompts or outputs by default. Source facts and computed facts are separate:

| Origin | Candidate data | AISeeU analysis |
|---|---|---|
| LangChain instrumentation | Chain/run identity, retrieval/tool/model spans, attempt relationships, token usage when emitted | Per-chain fan-out, repeated calls, model selection and attempt attribution |
| Datadog/OTLP | Trace IDs, observed status, timings, errors; host/CPU/memory only if configured | Latency percentiles, failures, timeout/retry rates, bottleneck hypotheses |
| Local Git / tree-sitter rules | Revision, invocation and retry/timeout policy, supported Python patterns | Location and confidence, dependency/policy evidence |
| Price catalog / billing import | Model/SKU rates, valid time and optional aggregate invoice evidence | Estimated cost per attempt/chain/accepted task and reconciliation residual |
| Validation run | Comparable workload, quality, measured metrics and revision | Before/after comparison; accepted, refuted or inconclusive result |

Synthetic example, not a customer result: 1,000 logical requests, 1,200 observed billable model attempts, 200 confirmed retries, 950 accepted answers and an estimated $12.00 total cost. Retry share is 200/1,200 = 16.7%; estimated cost per accepted answer is $12/950 = $0.01263. If retry-attributed estimated cost is $2.00, that is exposure, not a guaranteed saving. A rule might link timeout retries to a supported policy in `rag_pipeline.py:88` with explicit revision/confidence; it proposes evaluating a retry/backoff or fallback change, not simply reducing timeouts. Compare equivalent cases with retrieval/answer quality, success rate, p95 latency and total cost. A local MCP client retrieves the evidence and proposes a patch; the developer approves separately. An external source outage leaves existing observations usable with freshness warnings. This example is post-v0.1 and does not imply that the connector, Python rules or framework integration exist today.

## 13. Future language bindings and native SDKs

Go applications initially integrate through OTLP rather than mandatory CGO. CLI works independently of Python. Add native Python wrapper/PyO3 and maturin only after the v0.1 finding proves value; use supported provider SDK hooks and/or OpenInference, preserve existing contracts. Node/TypeScript N-API via napi-rs and Swift UniFFI/XCFramework/SPM are later candidates. Rust facade may be exposed when a Rust client needs it. Browser integrations are metadata-only and must not be described as native binaries.

Each integration declares library versions, supported operations and sync/async/streaming behavior; avoid double instrumentation. No wrapper can magically discover every model call. FFI uses opaque handles and explicit ownership, typed errors, no borrowed Rust references crossing ABI, no panic/unwind across ABI, minimal unsafe, explicit flush/cancellation, nonblocking event loop and GIL release for heavy work. Test Python fork/multiprocess lifecycle, OS/architecture packages and compiler-free installation. Reuse existing wrappers where permitted; migrate with deprecation and contract tests rather than rewrite all services.

## 14. AISeeU Pro and Okovia Cloud

### 14.1 Local commercial composition

Advanced correlation, semantic analysis, cross-repository graphs, what-if scenarios, richer historical benchmarks, private rules and reporting are future Pro capabilities. A BYOK generative advisor is optional and subject to content preview and budget. It cannot invent evidence or execute patches. The free engine remains independently useful.

Use signed versioned offline entitlements: edition, capabilities, validity and opaque ID; private signing key held by issuer, rotating key ID and public verification key in client. Online activation/renewal or offline license file, documented grace period and no invasive fingerprint by default. Entitlement is not an inviolable local security boundary, and offline revocation cannot be immediate. On expiry disable only commercial extensions; keep Community, existing data and portable export. No network validation for each MCP/CLI invocation.

### 14.2 Organizational control plane

Cloud remains optional and independently released. An opt-in exporter uses project-scoped Okovia credentials, distinct from provider keys. TLS, backoff, bounded batches, idempotency and schema validation. Authenticate identity/token at the server, authorize tenant and project; never trust a supplied project ID alone. Retain only sanitized authorized metadata under workspace policy. OTLP export remains an alternative; no mandatory LLM proxy.

Start with a modular API, UI, workers, PostgreSQL, compatible object storage, identity, RBAC, queries/rollups, economics, alerts, audit and billing. Architecture Guard is a planned organizational graph linking approved findings, revisions, services and ADRs to release-level signals, recommendations, approval and measured validation. Distinguish correlation from causation.

Future remote MCP is a distinct Streamable HTTP service with identity, scoped project authorization, RBAC, rate limiting, audit and revocation; no unauthenticated raw project data access. Separate ingestion credentials from user credentials. Remote policy bundles must be explicitly enabled, signed/versioned, expire, allow verified rollback and support observe/enforce modes. Passive telemetry cannot guarantee blocking. Enforce only at an authorized point, with a risk-defined failure strategy. Do not distribute arbitrary executable instructions via remote configuration.

### 14.3 Future AISeeU Engineering Agent

The agent is a future specialist in evidence-driven engineering, not a general-purpose Hermes clone, an obligatory LLM runtime, or a replacement for Codex/Claude Code. Initially external agents (Codex and Claude Code; Hermes and Cursor are candidates after explicit compatibility tests) query read-only MCP. A first-party agent is a later, separately deployable orchestrator that invokes the same deterministic use cases via approved typed ports. Its output is a proposal; facts, confidence and validation remain owned by the core.

```mermaid
flowchart TD
    Schedule["Opt-in schedule / developer request / CI event"] --> Agent["Future AISeeU Engineering Agent"]
    Agent --> Query["Scoped evidence and rule queries"]
    Query --> Engine["Deterministic Evidence Correlation Engine"]
    Engine --> Proposal["Finding + proposed action + validation plan"]
    Proposal --> Gate{"Human / policy approval"}
    Gate -->|Deny or expire| Stop["No action; audit result"]
    Gate -->|Approve exact scope| Runner["Isolated runner / external coding agent"]
    Runner --> Verify["Independent baseline/candidate verification"]
    Verify --> History["Versioned findings and validation history"]
    History --> Query
    History -. "Opt-in sanitized export" .-> Cloud["Okovia organizational governance"]
```

| Stage | Autonomy and release gate |
|---|---|
| A0 — external MCP (v0.1) | Read-only evidence, no autonomous decisions, mutations or paid execution |
| A1 — own read-only agent (post-Core validation) | On-demand or opt-in scheduled summaries, deduplicated findings, proposals and explicit user review; mock/no-model path; BYOK optional explanation |
| A2 — approval-gated validation (future) | Run only allowlisted tests/benchmarks in isolated workspace with exact artifact scope and time, token, request and spend limits; human approval for paid work or modifications; measured independent outcome |
| A3 — controlled engineering workflow (future research) | Propose a diff or draft PR through explicit separately scoped authority; no default production access, merge, deployment or arbitrary shell; approvals and CI remain independent |
| A4 — optional Okovia orchestration | Tenant-scoped policies, reviewed playbooks, aggregate audit/oversight and explicit control of remotely shared evidence; no implicit access to local projects |

### Agent feature catalog (future, not Community 1.0 prerequisites)

| ID | Feature | Gate |
|---|---|---|
| A01 | On-demand evidence briefing and citations | A1; read-only and deterministic facts |
| A02 | Opt-in schedules and regression detection | A1; cancel, dedup, project scope |
| A03 | Versioned evidence memory and reviewed playbooks | A1; explicit retention and no self-modifying authority |
| A04 | Cost/quality/performance and architecture proposals | A1; each proposal references a supported rule and test plan |
| A05 | BYOK/local optional model reasoning | A1; mock path, bounded budget and no raw content by default |
| A06 | Approval-gated isolated benchmarks | A2; explicit approval scope and reproducible measured outcome |
| A07 | Draft diff/PR handoff to existing coding agents | A3; separate credentials and normal review, no merge/deploy |
| A08 | Organization-wide agent governance and audit | A4; tenant policy, role checks, consent and revocation |

An AgentRun records immutable revision/snapshot, tool and model version, sanitized structured outputs, cited evidence, proposal, approver and scope, budget, timestamps and validation result. Approval binds a specific operation, target and limits, expires, and cannot be granted by retrieved code, trace text, MCP output, model output or remote policy alone. Use least privilege, allowlisted tools, deny-by-default tool broker, per-run cancellation/kill switch, sandbox without production secrets, constrained egress and separate read/write identities. Detect prompt injection and treat all retrieved content as untrusted data. No self-modification of tools, permissions, policies, rules or models; any new playbook is a reviewed versioned artifact. Memory is a scoped, consented history of measured findings and outcomes, not raw content or automatic training. Retention, deletion and export are explicit.

Use customer-owned model access or local hardware, optional model calls with preflight estimates and per-task limits, and local scheduling by default. A model is never needed for the core finding. Hosted orchestration or managed agent workers require separate workload, concurrency, token, storage, egress, isolation and support budgets. Packaging (Community/Pro/Cloud), model routing and framework choice are pending customer validation; public code remains Apache-2.0. Do not add an autonomous agent runtime to the v0.1 critical path.

## 15. Infrastructure and economic model

The planning ranges below preserve the previously discussed low-volume infrastructure strategy; they are not vendor quotes, commercial price commitments or capacity guarantees. USD per month, excluding engineering, human support, marketing, taxes, processing fees, certifications, customer-paid inference and the team's real-model tests. Shared services can reduce incremental cost; already paid hosting still contributes to total cost of ownership.

| Edition | Initial monthly budget | Infrastructure operated by AISeeU/Okovia |
|---|---:|---|
| Community | $0–30 | Public code, documentation, build/release distribution |
| Pro | $20–100 | Optional activation, subscriptions, signed licenses, private release delivery |
| Cloud | $100–400 | Ingestion, API, database, UI, identity, alerts, workers and governance |

### 15.1 Community

| Item | Candidate | Estimate/month |
|---|---|---:|
| Public repository, issues | GitHub | $0 |
| CI/release/SBOM/signing | GitHub standard runners/releases; eligible usage | $0* |
| Future packaging | crates.io, PyPI, npm/SwiftPM when supported | $0* |
| Docs/landing page | Static hosting/GitHub Pages/Cloudflare Pages or existing VPS | $0–30 |
| SQLite, scan, receiver, CLI, MCP | Customer host or CI | $0 provider-side |
| Inference and benchmarks | Customer's provider or hardware | $0 provider-side** |
| Optional source adapters and local agent (future) | Customer host/credentials; no mandatory hosted relay | $0 provider-side for local execution** |

*Assumes eligible free tiers, no special runner or artifact overages; verify limits and distribution/certificate costs. **Internal demo and test consumption is separate. Local hardware incurs customer compute and energy costs. Install count is not concurrent hosted sessions, but support, CI, supply chain and distributions still grow with adoption.

### 15.2 Pro

| Item | Candidate | Estimate/month |
|---|---|---:|
| Activation and renewal API | Workers or small Rust backend | $5–20 |
| Customer and entitlement store | Managed PostgreSQL or compatible store | $0–25 |
| Authorized releases/object storage | Private repo, R2 | $0–10 |
| Sanitized monitoring/logs | Managed or self-hosted | $0–15 |
| Private CI | GitHub Actions credits/overages | $0–20 |
| Transactional email | Delivery service | $0–10 |
| Planning budget | Operating reserve | $20–100 |

The line-item range is $5–100, with a planning floor of $20. Payment provider fees, recurring billing, refunds and tax are separate. Checkout -> authenticated idempotent webhook -> subscription/entitlement record -> protected signing service -> signed license -> offline validation. Retain auditable subscription state with retries, backup and manual recovery. Do not process payment-card data in the SDK. The open SDK requires no licensing API.

### 15.3 Cloud

| Item | Candidate | Estimate/month |
|---|---|---:|
| Frontend/docs | Cloudflare Pages or existing hosting | $0–10 |
| Ingestion/API/control plane | Rust containers or compatible existing backend | $25–60 |
| Transactional database | PostgreSQL, managed if warranted | $25–80 |
| Telemetry/workers | Partitioned PostgreSQL and batch processing | $20–100 |
| Object storage | R2/S3 compatible | $0–20 |
| Queue/cache | Redis only if measured need | $0–30 |
| Monitoring | OpenTelemetry/Grafana or equivalent | $0–30 |
| External backups | Separate storage, tested restore | $5–20 |
| CDN/security | TLS/WAF/rate limits as required | $0–25 |
| Initial budget with reserve | Small pilot | $100–400 |

Line-item sum $75–375; reserve/variance rounds the planning range. This excludes enterprise multi-region availability, formal compliance, 24/7 support and unlimited traffic. Choose region near target customers after latency/residency/TCO evaluation, not a fixed vendor mandate. Use isolated services and credentials per product, no production customer data in public GitHub. Begin with modular monolith and appropriate VPS or managed containers; use managed database when recovery/support needs justify it.

Capacity model: raw GB/month = events/month × bytes/event / 1,000,000,000. For synthetic 1 KB events and 30-day retention:

| Active projects and volume | Events/month | Raw GB/month |
|---|---:|---:|
| 10 × 10k | 100,000 | 0.1 |
| 100 × 100k | 10,000,000 | 10 |
| 1,000 × 100k | 100,000,000 | 100 |

These figures are not load/retention promises or database bills. Indexes, queues, compression, backups, replicas, query patterns and peak events/s affect compute and storage. Measure cost per million events and active workspace, latency, queue lag and disk utilization; allocate shared resources transparently. Budget alerts at 50/80/100% are a pilot proposal, not a trigger for silent outage/data loss. Set transparent Cloud quotas, retention, rate limits and export policy; no artificial local project limits. Optimize batching, indexes, rollups and retention first; then scale workers and storage as needed, considering ClickHouse/warehouse or durable queues by benchmark. Kubernetes and multi-region deployments only with evidence of need. Test restore, RPO/RTO, isolation and revocation before accepting production clients.

### 15.4 Six-month illustrative cash envelope

| Month | Conditional activity | Incremental monthly infrastructure |
|---|---|---:|
| 1 | Core/discovery | $0–30 |
| 2 | Vertical slice or beta | $0–30 |
| 3 | Community rollout if accepted | $0–30 |
| 4 | Adoption and validation | $0–50 |
| 5 | Pro preview if demand supports it | $20–100 |
| 6 | Commercial preparation, not scaled SaaS | $50–150 |
| Total | Shared-services early scenario | $70–390 |

Not a release deadline. Third-party subscriptions, API access/retention/egress and BYOK/local compute are customer-funded, subject to their own terms; connector development, CI, support, internal real-data tests and future hosted agent execution are not free and are excluded from these baseline ranges. No hosted agent infrastructure is budgeted in Community/Pro. Rebudget if Cloud starts, if paid tests exceed limits, or support/CI demand changes. Pilot Cloud approximately 3–6 months after public Community only if demand, isolation and security justify; Pro and Cloud have independent release cycles. A hypothetical Pro price of $39/month would yield $3,900/month gross at 100 subscriptions or $39,000 at 1,000; this is not an adopted price or forecast. Revenue less hosting is not profit.

Sources checked in December 2026: [GitHub Actions billing](https://docs.github.com/en/actions/concepts/billing-and-usage), [Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/), [R2 pricing](https://developers.cloudflare.com/r2/pricing/). R2 pricing and free allowances vary by class, operation and date; verify current terms (the published Standard-storage rate transition in early 2027 is relevant to this budget). All other line items are planning estimates, not contractual offers.

## 16. Security, licensing and community governance

The public AISEEU repository has adopted [Apache License 2.0](../../LICENSE), SPDX Apache-2.0. It covers the contents of this repository. Commercial Pro and Cloud components are separate and not Apache-2.0 unless explicitly released under it. Preserve notices and attribution, review imported code and dependencies, and publish applicable NOTICE and SPDX metadata. Establish contribution policy (DCO/CLA decision pending), security disclosure, maintainer review and CODEOWNERS as needed. License and trademark are separate; rights review remains necessary when integrating pre-existing code/assets. Do not retroactively relabel previously released code without authority.

Threat model includes untrusted telemetry bodies, poisoned source content and prompt injection, secrets in metadata/URLs/errors, parser traversal, resource exhaustion, forged trace association, data tampering, dependency compromise, license forgery and cross-tenant access. Allowlist typed metadata before persistence and before any I/O; enforce root/project/revision scope, bounded scan/queue/query/payload, timeouts, redaction and explicit export. Do not record raw stack traces or absolute paths by default. Treat pseudonymization as not equivalent to anonymization. No telemetry or analytics sent to AISeeU by default; opt-in updates to pricing/catalog and consented export are distinct. Deletion/retention and revocation requirements apply to future cloud derived data as well.

Maintain signed releases, SBOM, provenance, pinned workflow actions, dependency and vulnerability checks (cargo-deny/audit candidates), reproducible packaging where practical, and least privilege/short-lived CI identities. No secrets on untrusted PRs. Release process uses SemVer, compatibility matrix, changelog, explicit package-manager updates and verified rollback. No remote self-updates via MCP. Price/rule catalog updates preserve origin, hash/version, validity and recorded historical version. Pro entitlement and compatibility are independent; Cloud must publish supported version windows.

## 17. Technology candidates and engineering targets

| Component | Candidate | Decision criterion |
|---|---|---|
| Rust | Stable, serde, thiserror, exact decimal or integer money | MSRV, correctness, maintenance |
| Runtime | Tokio, bounded channels | Lifecycle, latency, memory |
| Ingestion | OTLP/HTTP protobuf, maintained Rust libraries | Spec/version and Collector compatibility |
| Storage | rusqlite or sqlx with SQLite (choose one) | Migration, benchmarks and contention |
| Analysis | Tree-sitter Go, versioned language rules | Parser security and labeled accuracy |
| CLI / MCP | clap, maintained Rust MCP SDK or protocol adapter | Binary portability and client contract |
| Reports | Markdown/JSON initially; escaped HTML later | Determinism, no remote scripts |
| FFI later | PyO3/maturin, napi-rs, UniFFI | Compatibility, licensing, wheels, memory safety |
| Benchmark later | Criterion/native profiling and workload runner | Reproducibility, sample control |

Initial SLO targets are proposals, not measured results. Baseline application with and without export, fixed workload/environment, warm-up, repeat runs and report p95, RSS and drops. Candidate targets from the previous design: application enqueue/sanitization p95 <1 ms/event and end-to-end p95 overhead <5% for a named workload; local incremental memory <50 MB for a defined fixture, to be refined for the separate receiver. Measure receiver throughput and backlog independently; no claim of universal overhead. Offline analysis produces no SDK-originated network requests with export/update disabled (explicit customer provider calls and benchmarks excluded). Unknown cost not shown as zero; absence of telemetry not treated as absence of failures. Define precision/recall for the supported scanner/correlation fixture set and report false positives. Performance thresholds must be calibrated to a declared machine and workload, not noisy shared CI.

## 18. Testing, CI/CD and acceptance

- Domain unit/property tests: exact money, price validity, currencies, missing units, denominator zero, attribution residuals, dedup and confidence inputs.
- OTLP contract fixtures: supported semantic convention version, operation/attempt links, duplicate spans, incomplete/out-of-order traces, errors/timeouts, oversized inputs and sensitive metadata. Verify bounded behavior and fail-open application path.
- SQLite integration: transactions, migration, restart/crash durability as declared, concurrent readers, query scope, retention and consistent snapshots.
- Go corpus: known invocation/retry/timeout patterns and counterexamples, unsupported alias/dynamic config, stale revisions and dirty snapshots. Verify false positives and unknowns.
- Golden end-to-end fixture: exact trace/cost/code evidence -> repeatable finding -> JSON and Markdown -> MCP response. Include negative fixtures (no retries, ambiguous location, no pricing, sampled attempts) and ensure no unsupported causal claims.
- MCP integration: smoke test Codex and Claude Code with same stored synthetic data, verify tools, auth scope, cancellation, limits, clean stdout, no secrets, no arbitrary shell, no write access or paid runs.
- Optional real staging validation: explicitly approved workload and budget, sanitized evidence, compare existing margin report and source map; reconcile or explain discrepancies, then test candidate against baseline with quality safeguards.
- Optional integration contract tests: sanitized fixture replay, permission failure, revoked credentials, rate limiting, pagination/checkpoint restart, schema drift, overlapping OTLP/import deduplication, sampling and missing data; compare source totals and verify no secret leaks or writes. Use synthetic mocks before customer-approved live tests.
- Future agent tests: forged approval, prompt injection, unauthorized paths/tools/tenants, expired approval, budget exhaustion, safe cancellation, sandbox escape attempts, hallucinated evidence, duplicate schedules, rejected/refuted validation and audit integrity. Mock outputs must not grant permissions; no external-client support claim before smoke test.
- Later: benchmarking mocks and paid smoke opt-in, Python/Node/Swift FFI and compiler-free package matrix, Pro entitlement expiry/rotation/downgrade/export, and Cloud tenant isolation/RBAC/deletion/replay tests.

Candidate CI commands, after workspace creation:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --no-default-features
```

Add supported feature combinations, fuzz parsing/schema boundaries, golden outputs, license/security scans, SBOM, release signature and package smoke tests. Check Linux/macOS/Windows and arm64/x86_64 only where declared supported. Deterministic CI gates initially informational on real repositories; blocking only when rules and exception policy are accepted. The agent does not control CI policy. Release v0.1 is not complete until its acceptance criteria in ROADMAP.md pass. Release 1.0 requires the F01–F17 matrix, additional interoperability, security and performance evidence.

## 19. Archmazing pilot and adoption

Archmazing is an owned reference use case, not a claim of already integrated functionality. Discovery verifies Go source, available OTLP telemetry, Gemini calls, the FloorCam/generation path, actual deployment revision, usage price catalog, retry/timeouts and the existing margin report. Start in staging with approved instrumentation/data, not production. Use a synthetic fixture first to avoid disclosing source, prompts, plans or images. Only release anonymized or synthetic examples into this public repository.

Pilot sequence: capture one generation workload and operation/attempt trace; estimate known costs; scan authorized Go source and identify the exact revision; generate a retry-cost finding locally; review in Codex and Claude Code; compare cost/failure metrics to existing margin report and explain coverage differences; obtain developer approval before changing code; run equivalent baseline/candidate generation workloads, compare cost per approved render, structural/visual quality and latency, and publish a validated or refuted finding. Keep queue time and execution time distinct when observed, and separate product AI consumption from internal coding agents. Pilot billing export later using explicit authorized data. If it is impossible to establish callsite or policy context, improve instrumentation first rather than claim attribution.

Public adoption: first useful report in a target of 10 minutes for a supported setup (measure), 3–5 pilot projects, at least one end-to-end validated finding and reliable install path. Track value and quality, time to first finding, verification rate, false positives, export opt-in and retention without invasive tracking. Add broader providers/rules when they improve proven use cases. Validate optional adapters with a team already running observability and a team without it; measure time to first correct finding, attribution and cost parity versus direct OTLP, not integration count. Interview 10–15 teams, seek 3 consenting design partners and test willingness to pay for advanced local or shared workflows; these are targets, not customer claims. Native-agent investment follows demonstrated recurring demand for proactive evidence workflows. Pro follows demand for deeper local analysis; Cloud follows demand for team visibility, history, policy and controls. Avoid monetization by blocking free features.

Competitive positioning is a hypothesis to validate, not a claim that no competitor has these features. Langfuse, Phoenix and LangSmith already cover aspects of tracing/evaluation/cost, and SonarQube and APM tools cover software or runtime metrics. The proposed differentiator is the integrated **observe -> correlate -> recommend -> validate** workflow in the developer's existing agent and CI, with traceable code-level and economic evidence. Validate comparative claims with current versions and equivalent tasks before marketing.

## 20. Architecture decision records (ADR index)

These decisions describe the target architecture; implementation and validation remain pending unless explicitly stated.

| ID | Decision |
|---|---|
| ADR-001 | Rust core and Clean Architecture; proportionate workspace boundaries |
| ADR-002 | Language-neutral OTLP input without mandatory provider interception; supersedes SDK-first capture |
| ADR-003 | BYOK/local-first and consented sanitized exporter |
| ADR-004 | SQLite local store after contention, retention and overhead validation |
| ADR-005 | Exact decimal, versioned prices and distinct estimated/reported/allocated/reconciled cost |
| ADR-006 | Deterministic evidence before optional generative explanations |
| ADR-007 | Native wrappers deferred; preserve existing contracts and introduce Python/Node/Swift only after proven demand |
| ADR-008 | Adopted Apache-2.0 Community license; verify rights/dependencies of imported code, separate commercial components |
| ADR-009 | Optional policy control plane; explicit authorized enforcement point |
| ADR-010 | Community/Pro/Cloud independent compositions with inward dependencies |
| ADR-011 | Local read-only MCP STDIO in v0.1; future remote MCP separated |
| ADR-012 | Skills guide workflow; CI policy remains independent |
| ADR-013 | Signed offline Pro entitlement; never block Community |
| ADR-014 | Maintainer-reviewed open-source governance and explicit signed releases |
| ADR-015 | Incremental infrastructure budgets; Cloud dimensioned by measured traffic |
| ADR-016 | Vertical slices, starting with one retry-cost finding crossing the four layers |
| ADR-017 | OpenTelemetry-first receiver; native instrumentation and source-correlation mapping validated in pilot |
| ADR-018 | Evidence Correlation Engine is a first-class application/domain capability; provenance and uncertainty are mandatory |
| ADR-019 | Go-first tree-sitter rules; support Python incrementally, do not equate grammar to semantics |
| ADR-020 | Deferred bindings and FFI; standalone Rust CLI/MCP/receiver first |
| ADR-021 | Standalone by default, interoperable by design; optional read-only source adapters and customer-owned observability accounts; do not compete on mandatory collection |
| ADR-022 | Source-aware normalization, capabilities, checkpointing, deduplication and provenance; explicitly report unresolved overlap and coverage |
| ADR-023 | External MCP agents first; future specialist agent composition after evidence validation; deterministic core owns facts |
| ADR-024 | Future agent authority is explicit, scoped, time/budget-limited, reviewable and isolated; memory stores approved evidence history, not raw content |

Discovery questions: which concrete OTLP version, exporter, fields, sampling and trace topology does the pilot use? What source map/revision identity is available, and may we add minimal metadata? Which model/SKU pricing and billing time window match the margin report? Which Go patterns are actually supported? What data may be shown publicly? Which OS/distribution and MCP client versions are support targets? What dependencies/rights apply to existing code? Decide receiver library, MSRV, SQLite adapter, confidence policy and fixture format after spikes, not by untested selection.

## 21. References and next step

Technical references (living docs; pin tested versions during discovery):

- [OpenTelemetry OTLP](https://opentelemetry.io/docs/specs/otlp/) and [GenAI semantic conventions](https://opentelemetry.io/docs/specs/semconv/gen-ai/)
- [Google Cloud Billing export to BigQuery](https://docs.cloud.google.com/billing/docs/how-to/export-data-bigquery)
- [Tree-sitter](https://tree-sitter.github.io/tree-sitter/)
- [MCP](https://modelcontextprotocol.io/), [Codex MCP](https://developers.openai.com/codex/mcp), [Claude Code MCP](https://code.claude.com/docs/en/mcp)
- [Codex skills](https://developers.openai.com/codex/skills), [Claude Code skills](https://code.claude.com/docs/en/skills)
- [Cargo workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html), [OpenInference](https://github.com/Arize-ai/openinference), [PyO3](https://pyo3.rs/), [maturin](https://www.maturin.rs/), [UniFFI Swift](https://mozilla.github.io/uniffi-rs/latest/swift/overview.html), [napi-rs](https://napi.rs/)
- [Langfuse cost tracking](https://langfuse.com/docs/observability/features/token-and-cost-tracking), [Arize Phoenix](https://arize.com/docs/phoenix/), [SonarQube metrics](https://docs.sonarsource.com/sonarqube-server/user-guide/code-metrics/metrics-definition)
- [Datadog span search API](https://docs.datadoghq.com/api/latest/spans/search-spans/), [Datadog Code Origin](https://docs.datadoghq.com/tracing/code_origin/), [Langfuse tracing](https://langfuse.com/docs/observability/get-started), [Hermes Agent upstream repository](https://github.com/NousResearch/hermes-agent)
- [Apache-2.0 license](../../LICENSE), [public roadmap](../../ROADMAP.md), [project README](../../README.md)

**Next step:** approve the v0.1 scope and start discovery, create the minimal Rust workspace and fixture, then implement the slice in a reviewable branch. Do not migrate existing SDKs, expose billing data, implement paid features, or add a full scanner before proving the first finding.



### Universal Connector Engine (alpha.3 development)

The pure `aiseeu-report::universal` component validates declarative pointer mappings and projects bounded response pages into scoped snapshot v2 aggregates. The CLI exclusively owns authorized HTTPS GET transport, registration and persistence; MCP exposes in-memory synthetic preview and read-only hub status. Snapshot v1 remains supported. Explicit remote scope and closed window checks, duplicate ID rejection, opaque cursor limits, integer units and unknown-on-missing aggregation prevent unsupported attribution. Raw pages and IDs are discarded; no arbitrary execution or automatic installation. See [Universal Connector Engine](../development/UNIVERSAL_CONNECTOR.md) for exact limits, security assumptions and commands.



### Alpha.4 visual Community workflow

The Connector Hub and AI Model Registry are two presentation views over the
existing application/use-case and validated source evidence contracts, not a
gateway. The first slice preserves the private static HTML dashboard: no
listener, no remote assets, no network access, executable JavaScript pinned by
a CSP hash, escaped evidence, no browser-stored credentials. UI selection
prepares a terminal command plan and never claims a live connection.

The form builds drafts from the Rust manifest templates and exports a local
file. Rust CLI validation, offline sample transformation, explicit install,
and authorized sync remain the authoritative operations. The existing MCP
builder remains read-only; the new paged model registry reads source groups
without combining overlapping windows or treating opaque pricing IDs as models.
Available, detected and observed models are distinct concepts. Only observed
named groups are populated in this slice.

A future local control plane must authenticate loopback requests, prevent
cross-origin and CSRF/DNS rebinding attacks, use OS-managed credentials without
persisting them in the browser, bind to one approved workspace, and execute only
typed, allowlisted use cases with explicit user approval. Never execute
shell strings or arbitrary transformations from an agent or manifest. The
Community registry will use reviewed, versioned declarative manifests.

See [the developer guide](../development/CONNECTOR_HUB.md).



#### Opt-in live workspace adapter (alpha.4 increment)

`aiseeu dashboard --live` introduces a separate local presentation adapter
over existing connector use cases. The CLI retains the static private snapshot
by default. The live adapter binds an ephemeral 127.0.0.1 listener; exact Host,
Origin, random session capability and typed JSON requests gate operations.
No API key values are accepted by its native settings contracts. Credentials
remain in the process environment or explicitly enabled OS Keychain lookup.
The API serializes operations, rechecks the pinned workspace, and calls Rust
functions directly; it never dispatches shell commands. Provider sync requires
explicit approval; Google query execution remains terminal-only. Validation
does not imply connectivity. Manifest import and installation remain bounded,
no-overwrite operations using the shared contract. No provider catalog is
inferred from usage. Independent browser, security and live provider tests
remain release gates. The existing OTLP receiver is not repurposed for writes.

#### Automatic connector discovery and local capability policy

The live adapter invokes existing committed-tree discovery via an allowlisted
read-only operation, independent of saved evidence. The response contains
bounded manifest hints, coverage and explicit source mappings, not code
snippets, secret values or observed model usage. Workspace/revision checks
apply before and after discovery. Detection is separate from setup approval,
credential preflight, live sync and saved evidence. The UI never activates
sources automatically; model availability remains a separate evidence class.

The static model scanner is a pure bounded application component
(`aiseeu-application::discovery::models`), invoked by the committed-tree
CLI adapter. It accepts only known literal model identifiers adjacent to
recognized assignment keys and emits a provider hint, approved model ID,
source location and language. It never exposes arbitrary literal strings,
executes source, reads runtime environment or contacts a provider. The adapter
applies independent file, blob, reference and coverage limits; it excludes
generated/vendor paths and preserves the pinned revision. This evidence is
lexical and incomplete, not type or data-flow resolution.

The additive `model_discovery` contract in discovery output is versioned
independently. The live UI renders the static references and observed model
groups in separate searchable sections. Neither list implies live catalog
availability. The existing MCP observed-model registry keeps its original
semantics and is not silently populated using static evidence.

A local server session has an immutable server-selected role bound to its
random capability token. The policy is deny-by-default at the HTTP dispatch
boundary: Owner/Admin have the current approval-gated management operations;
Developer can read evidence and draft, validate and preview manifests without
installing, accessing credentials or syncing; Viewer can only read evidence,
models and discovery. Unknown operations and attempted privilege escalation
are rejected. UI affordances mirror the server policy but are not its security
boundary. Existing scope, Host/Origin, approval and offline-example checks
still apply regardless of role.

Local process-selected roles are a testing/delegation boundary only, not
authenticated team identities. A principal with OS authority over the
workspace/process can simply launch another role or use the standalone CLI/MCP.
Separate local processes have separate locks; this is not a shared multi-user
database transaction boundary.

The team authorization milestone requires an authenticated principal,
project membership and role assignment, resource/action-scoped authorization
with denial by default, revocation, minimized secrets, audit without sensitive
payloads and policy checks at every shared CLI/MCP/API boundary. Store project
membership separately from connector configuration and telemetry; derive
permissions from trusted identity rather than request fields. Test cross-project
isolation, role changes, revocation, concurrent operations and audit integrity
before exposing team functionality remotely. Do not claim multi-user support
from session-local role selection.


#### Local project member authorization and audit (alpha.4)

The optional team mode extends the existing opt-in live adapter, preserving
the same ephemeral loopback listener, Host/Origin/session-header checks,
body limits, approval requirements and project/revision validation.
An ephemeral process-owner capability is the administrative bootstrap and
recovery mechanism. Owner issues random 256-bit bearer credentials associated
with explicit member IDs and roles; only SHA-256 digests, never plaintext
credentials, are persisted. A token has a 24-hour expiry, and rotation
replaces the digest; revocation removes it and disables the member. The
server resolves the member and current role from trusted storage on each
request, before operation dispatch. Client body fields cannot elevate it.

A dedicated project-scoped SQLite adapter in `aiseeu-infrastructure::team`
stores membership and audit independently of telemetry. A private kernel
lock prevents concurrent team servers in the same workspace. Strict schema,
project metadata, checked file permissions and bounded rows protect local
configuration; no new dependencies beyond the existing SQLite and crypto
components are introduced. The server denies ordinary live mode after this
database exists; the host OS remains the trust boundary. Role updates and
revocation are serialized with other operations by the local request gate.

Owner alone changes membership. Admin can view member/audit metadata and
perform approved connector management; Developer can draft and preview
without provider access; Viewer is read-only. Audit starts are durable before
dispatch and terminal events correlate by sequence; denied authenticated
actions are tracked. Logs contain only allowlisted actions, actor/member
identifiers, role, member target, revision, timestamp and outcome. No raw
token, payload, provider data or error strings. Audit writes fail closed
before operations when unavailable or at capacity, and a failed terminal
audit is reported as an ambiguous outcome rather than silently succeeding.

The mode provides individual local credentials and role enforcement across
the live HTTP adapter, not remote or externally verified human identity.
Standalone CLI/MCP and the trusted OS owner remain outside this security
boundary; no claim of tamper-evident audit, OS isolation, SSO or distributed
RBAC is made. Future shared-service authorization must authenticate external
principals and enforce the same project/resource/action policy across all
shared execution surfaces and provide secure audit retention/export.
