# AISeeU — Reference Architecture

**Rust core, Clean Architecture, local-first, evidence-driven AI & Software Engineering Intelligence**

Revision 4 | December 17, 2026 | Status: architecture RFC, implementation not yet released

Scope: AISeeU Community v0.1 through v1.0, with separate future AISeeU Pro and Okovia Cloud products. Community is licensed under [Apache-2.0](../../LICENSE). The roadmap is maintained in [ROADMAP.md](../../ROADMAP.md).

> This is a target architecture, not a claim about implemented or audited software. The v0.1 release proves one end-to-end finding rather than shipping a broad collection of partially built modules. Commands, data contracts, tools, budgets, and SLOs in this RFC are proposed and must be validated. Preserve existing external SDK contracts during any future migration.

## 1. Vision and goals

AISeeU connects runtime model behavior, economic impact, and software structure so engineers can understand what to change and verify the result. The primary technical asset is the **Evidence Correlation Engine**, not a standalone dashboard, scanner, model gateway, or LLM-generated advice.

The local Rust core normalizes telemetry, calculates costs, analyzes authorized code, links independent evidence, and produces reproducible findings. CLI and MCP use the same domain and application services. Native language wrappers can be introduced later; OpenTelemetry is the initial capture boundary. Applications continue calling their providers directly.

Goals: assess latency, timeouts, errors, retry rates, usage, throughput, model cost, and task quality; attribute spend by operation, feature, environment, and pseudonymous customer where authorized; distinguish measured facts, estimates and hypotheses; correlate observations to a source revision and policy; compare before and after controlled changes. Community must produce useful work without an account, commercial backend, or LLM subscription owned by AISeeU.

Non-goals: a universal LLM gateway, automatic code rewriting, guaranteed compliance, complete APM replacement, universal Big-O proof, access to internal model computation, or guaranteed attribution of invoice rows to individual invocations. The initial release will not implement all languages, providers, profiling, billing connectors, or evaluation frameworks.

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
| F13 | Interoperability | Versioned events, OTLP-first input, optional exporter, compatible SDK contracts |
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
| AI advisor | Agent interprets MCP evidence | Optional BYOK advisor | Organizational prioritization |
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
    Agent["Codex / Claude Code"] --> MCP["Local read-only MCP"]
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
    Adapters["Adapters: OTLP, SQLite, parser, pricing, billing"] --> Application
    Adapters --> Contracts
    Root["Composition root / lifecycle"] --> Adapters
    Root --> Application
    CLI["CLI"] --> Root
    MCP["MCP STDIO"] --> Root
    Bindings["Future native SDKs & FFI"] -.-> Root
    Pro["Future proprietary Pro composition"] -.-> Application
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

Not a release deadline. Rebudget if Cloud starts, if paid tests exceed limits, or support/CI demand changes. Pilot Cloud approximately 3–6 months after public Community only if demand, isolation and security justify; Pro and Cloud have independent release cycles. A hypothetical Pro price of $39/month would yield $3,900/month gross at 100 subscriptions or $39,000 at 1,000; this is not an adopted price or forecast. Revenue less hosting is not profit.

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

Public adoption: first useful report in a target of 10 minutes for a supported setup (measure), 3–5 pilot projects, at least one end-to-end validated finding and reliable install path. Track value and quality, time to first finding, verification rate, false positives, export opt-in and retention without invasive tracking. Add broader providers/rules when they improve proven use cases. Pro follows demand for deeper local analysis; Cloud follows demand for team visibility, history, policy and controls. Avoid monetization by blocking free features.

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
- [Apache-2.0 license](../../LICENSE), [public roadmap](../../ROADMAP.md), [project README](../../README.md)

**Next step:** approve the v0.1 scope and start discovery, create the minimal Rust workspace and fixture, then implement the slice in a reviewable branch. Do not migrate existing SDKs, expose billing data, implement paid features, or add a full scanner before proving the first finding.

