# AISeeU Roadmap

Status: planning; no listed software delivery is marked complete. Updated December 17, 2026. This roadmap implements the [reference architecture](docs/architecture/ARCHITECTURE.md) and is governed by evidence and acceptance criteria, not a fixed release calendar.

## Immediate priority: a unified Community experience

Pause expansion of native provider count until the first user journey works:
install via Homebrew, initialize one Git project, connect, sync, analyze and view
one local dashboard. See the [review increment](https://github.com/geomichelon/AISEEU/pull/21).

Acceptance gates (not yet a public release):

- Native Datadog and Google setup; no user-written import scripts or SQL.
- [Native LangSmith Cloud workflow run view](https://github.com/geomichelon/AISEEU/pull/23) under review, through the same local dashboard and connection flow.
- [Native Langfuse Cloud generation view](https://github.com/geomichelon/AISEEU/pull/22) under review, using the same connection and dashboard path.
- Single synchronization command and clear progress/failure messages.
- Source-separated project overview, local read-only browser view, unknown values
  preserved; no overlapping source totals.
- Independent acceptance against real approved provider data and Homebrew install.
- Unified MCP view, packaged demo variants, native credential convenience and
  additional providers follow after the first experience is validated.

Community serves one selected project at a time in its local dashboard. Pro and
Okovia Cloud remain later product tracks; do not require either to use Community.

## Strategy: one complete finding; standalone and interoperable

Each increment must demonstrate an end-to-end engineering decision: collect evidence, attribute cost/behavior, connect to the correct source revision, explain a finding and validate the impact. An additional isolated engine is not sufficient for release. Focus first on Archmazing's Go-based workload and existing OpenTelemetry instrumentation, after verifying availability and authorization.

| Target | Vertical slice | Evidence of completion |
|---|---|---|
| v0.1 | Retry & Cost Intelligence | One trustworthy retry-cost finding linking observed attempts, estimated cost, invocation and retry/timeout policy, available through local MCP |
| v0.2 | Billing Reconciliation | Same finding with authorized provider aggregate reconciliation, variance, attribution coverage and explicit unknowns |
| v0.3 | Model Performance Intelligence | Fair comparison, quality and cost per accepted task; optional LangChain mapping |
| v0.4 | Architecture Intelligence | Additional findings linking architecture to runtime/cost; first external observability adapter candidate |
| v0.5 | Complexity Intelligence | Evidence-based time/space hypotheses and measured profiling/baseline regressions |
| Community 1.0 | Harden and distribute | F01–F17 acceptance matrix, supported connector contracts, compatibility, security, docs and releases |
| Future Agent | Evidence-driven specialist | Separately gated read-only pilot, then approval-gated validation if demand and security justify |

These are proposed milestones, not delivered capabilities. AISeeU is an evidence integration layer, not an inference gateway: production requests remain direct or use the customer's existing gateway. Optional adapters reuse existing telemetry under customer-owned observability accounts (BYOO); external subscriptions and model accounts (BYOK) remain customer-funded. No external tool subscription or LLM is required for deterministic local analysis. No fixed date is promised; v0.1 can be split into alpha iterations, and later milestones can be adjusted based on evidence. A billing connector is not mandatory for v0.1. Python bindings, Node, Swift and native wrappers are not prerequisites for the first finding.

## v0.1 — Retry & Cost Intelligence

### Phase A: discovery and minimal Rust workspace
- [ ] Inventory pilot telemetry, exact source revision, Go invocation/retry patterns, actual model billing units and existing margin report.
- [ ] Define approved staging evidence and data-sharing boundary; create synthetic fixtures; no private source or actual client records in this repository.
- [ ] Create Rust workspace, CLI composition, domain entities and versioned schemas; establish source port/provenance boundary without implementing third-party connectors.
- [ ] Select and pin Rust toolchain, SQLite adapter, OTLP/HTTP library, Go tree-sitter grammar, MCP library candidates and declared client support; verify licenses.

### Phase B: telemetry and economics
- [ ] Local OTLP/HTTP traces receiver, configurable loopback, bounded input, redaction and explicit project scope.
- [ ] Normalize operation/attempt, trace context, duration, timeout/error, cost usage, feature, model, deployment revision and callsite metadata.
- [ ] Store observations idempotently in SQLite, including missing-field reasons and coverage.
- [ ] Implement versioned Gemini pilot price catalog and exact decimal estimates; distinguish unknown cost from zero.
- [ ] Aggregate observed attempts, retries, timeout-related retries, costs and p50/p95 where supported.

### Phase C: source analysis and correlation
- [ ] Go tree-sitter scanner for one supported invocation and retry/timeout pattern, authorized source roots, exact revision and rule versions.
- [ ] Correlate runtime operation/attempt with source callsite and policy evidence; support unknown/ambiguous matches.
- [ ] Implement retry-cost finding with stable evidence refs, cost source, coverage, confidence reasons and limitations.
- [ ] Provide conservative candidate action and baseline/candidate validation plan; do not claim savings when not measured.

### Phase D: CLI, reports and MCP
- [ ] Proposed CLI init/doctor/receive/scan/analyze/report workflow.
- [ ] Deterministic Markdown and JSON from same snapshot.
- [ ] Local read-only STDIO MCP tools list_findings, get_finding, get_evidence, get_project_health and get_report.
- [ ] Smoke-test Codex and Claude Code, clean stdout, project authorization, payload limits, cancellation and no source mutations or paid operations.
- [ ] Document explicit setup, privacy and actual support matrix; package a verified binary for the declared initial target.

### Phase E: prove the loop
- [ ] Reproduce the synthetic golden finding from normalized OTLP + price catalog + Go fixture; test no-findings, missing price, unknown mapping, stale revision, duplicate events and sensitive payloads.
- [ ] Validate the same rule on an approved Archmazing staging workload; reconcile comparison against existing margin report at available granularity, explain discrepancies and disclose missing coverage.
- [ ] Retrieve the finding in **both** Codex and Claude Code; review before implementing any code change.
- [ ] Run equivalent baseline/candidate workload under approved budget and quality criteria, record measured deltas. If no improvement is found, report it honestly. A refuted recommendation is a valid validation result.
- [ ] Review security, resource bounds and privacy; publish release notes and known limitations.

### v0.1 release gate

All required above capabilities tested for the supported workload. A fixture returns the same structured finding on repeated replay; processing incomplete/corrupt/unlinked evidence never creates a fabricated cost, location or recommendation. One real staging case is manually reviewed, with a baseline and validated or refuted result and explanation. Cost is estimated if no invoice connector; no claim of exact per-operation billed amount. Do not block production traffic or modify customer code through MCP. No mandatory SaaS, license activation, native SDK, GPU, new account or paid LLM for deterministic local analysis.

## v0.2 — Billing Reconciliation

- [ ] Begin with customer-authorized BigQuery billing export snapshot/view and a bounded read-only import.
- [ ] Normalize provider time basis, project/SKU/model/currency, usage window versus invoice period, credits/adjustments and export freshness.
- [ ] Compare provider aggregate and estimated spend; retain residual and unknowns. Label weighted per-operation allocation separately from confirmed aggregate.
- [ ] Version report revisions for late billing data; preserve finance provenance.
- [ ] Extend existing finding with reconciled evidence where available, verify against pilot margin report. Add revenue/plan margin only with configured and approved data.
- [ ] Add further provider pricing/billing mappings incrementally; verify availability/semantics per service, not promised universal granularity.

## v0.3 — Model Performance Intelligence

- [ ] Support declared Gemini, OpenAI and Anthropic operations and Replicate pilot, with telemetry and price fixtures.
- [ ] Comparable dataset with workload equivalence, modality/resolution and quality criteria; budgeted BYOK runner, free mocks.
- [ ] Calculate measured latency/error/quality/cost per accepted task; display Pareto and coverage, avoid universal winner claims.
- [ ] Demonstrate an evidence-based model or fallback choice; validate quality against baseline.
- [ ] Add optional LangChain instrumentation/mapping if needed by adopters; verify chain, model, tool/retrieval relationships and avoid duplicate spans; no mandatory LangSmith.
- [ ] Add Python binding/instrumentation only if needed by actual adopters or pilot; otherwise continue OTLP-first.

## v0.4 — Architecture Intelligence

- [ ] Go rule expansion and separate Python grammar/rule packs. Distinguish syntax matches and semantic unknowns.
- [ ] Link redundant calls, retry boundaries, dependency relationships and architectural policies to runtime/cost observations.
- [ ] Add baseline/diff comparisons, reusable skills, local HTML reports and deterministic CI checks in observe mode.
- [ ] Review false positives and allow explicit exceptions; block only reviewed stable rules.
- [ ] Select one external read-only connector (Datadog or Langfuse) based on demand and API access; implement scoped references, manifest, pagination/checkpoint, bounded import, rate limits, freshness, deduplication with OTLP and validate an equivalent full finding.

## v0.5 — Complexity Intelligence

- [ ] Add code complexity hypotheses and opt-in native profiling for supported workloads.
- [ ] Connect measured CPU, memory, wall time, call count and cost; explain assumptions and limits.
- [ ] Compare controlled input sizes and before/after baselines with quality and correctness safeguards.
- [ ] Produce verified recommendations or explicit not-evaluated/refuted status.

## Community 1.0 — release hardening

Complete the [17-feature acceptance matrix](docs/architecture/ARCHITECTURE.md#22-community-10-target-capabilities), including coverage, Python integration in supported scope, installable native/CLI distributions, local MCP and skills, Markdown/JSON/HTML, stable schemas, baseline gates, privacy, documentation, migration/compatibility tests, supply-chain security, signing and supported OS/architecture checks. Measure overhead, scanner accuracy and time to first useful report. Validate with Archmazing and additional consenting projects. Publish SemVer and limitations. No required Pro, Cloud, new Go/Node/Swift binding, full semantic analysis or enterprise features.

## Integration feature backlog

Track I01–I15 in the [architecture integration catalog](docs/architecture/ARCHITECTURE.md#124-integration-feature-catalog-planned). All are planned; no support claim until contract and pilot verification.

- [ ] v0.1: I01/I02/I11/I12 foundations — standalone OTLP, provenance, local Git, Codex and Claude Code.
- [ ] v0.2: I03/I04 — scoped credentials/diagnostics, billing import.
- [ ] v0.3+: I05/I06 — provider usage/pricing/benchmarks and optional LangChain mapping.
- [ ] v0.4+: I07/I08/I10 — Datadog or Langfuse first based on pilot, other as validated; cross-source deduplication. Test a standalone project and one using existing observability.
- [ ] v0.5+: I09/I11/I12 extensions — LangSmith, Sentry, Phoenix and other sources, optional GitHub, Hermes/Cursor compatibility based on demand.
- [ ] Community 1.0: I13 — versioned connector contract and contributor fixture; no arbitrary dynamic native plugin execution.
- [ ] Commercial expansion: I14/I15 — advanced mapping, organization-managed credentials/policies and audit. Preserve basic Community capabilities.

## Future AISeeU Engineering Agent (separate release track)

Do not add agent orchestration to the v0.1 critical path. Validate recurring demand and the quality of deterministic findings first. External agents remain supported; no dependency on Hermes or any single model. Feature IDs A01–A08 in the [agent architecture](docs/architecture/ARCHITECTURE.md#143-future-aiseeu-engineering-agent) are future targets, not Community 1.0 prerequisites.

- [ ] A0: reliable read-only external MCP and manual developer-controlled verification.
- [ ] A1 / A01–A05: first-party read-only reports/proposals, opt-in scheduling, scoped evidence history, reviewed playbooks, optional BYOK and mock path. Gate: accurate citations, no invented facts, no autonomous mutations or paid jobs; usable cancellation and demand from design partners.
- [ ] A2 / A06: isolated approval-gated validation runner with scope, time, request and spend limits; audit and independent before/after checks. Gate: denial, expiry, budget, injection, isolation and wrong-project tests.
- [ ] A3 / A07: draft diff/PR handoff only with specific authority and independent review; no automatic merge, deployment or arbitrary shell. Gate: distinct read/write credentials and tested rollback/cleanup.
- [ ] A4 / A08: optional Okovia organizational agent oversight, tenant isolation, approved schedules, revocation and sanitized audit. Gate: demand, security and measured worker/cost capacity.

## Future products and expansion

- **AISeeU Pro:** independently plan private advanced correlation, cross-repository graph, what-if simulation, advanced rules/reports, signed local entitlement and optional BYOK advisor. Do not remove existing open features.
- **Okovia Cloud:** optional organization-wide dashboards, alerts, audit, shared architecture evidence and policy control; initiate pilot only after validated demand and tenant/security/retention readiness. Horizon of 3–6 months after public Community is indicative, not a promise.
- **Later bindings and providers:** Node, Swift, additional Python/Go integration helpers, broader multimodal pricing, metrics/logs, additional coding clients, remote MCP and enterprise identity as validated.

## Success metrics

Time to first useful finding; installation success; trace and cost coverage; reliable revision links; false-positive and unresolved-match rate; repeatability; number of baseline/candidate results actually validated; cost/quality/performance impact measured without conflating correlation and causation. Installs alone do not prove adoption. Maintain monthly infrastructure budgets from the architecture document and separate customer AI and observability charges; rebudget any hosted agent runtime independently. Measure connector setup time, parity with direct OTLP, provenance, unresolved overlap, and paid-pilot demand for advanced local or cloud workflows. Revisit milestones in issues based on reproducible evidence.

