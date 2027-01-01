# AISeeU Roadmap

Status: alpha implementation in development; checked items identify verified development increments, not completed releases. Updated December 20, 2026. This roadmap implements the [reference architecture](docs/architecture/ARCHITECTURE.md) and is governed by evidence and acceptance criteria, not a fixed release calendar.

## Public experimental alpha.2 distribution

- [x] Publish [v0.1.0-alpha.2](https://github.com/geomichelon/AISEEU/releases/tag/v0.1.0-alpha.2) from source `24ed8588e41a71f42edf5cbdc6939b99392a8af3`, native archives and checksum sidecars; [distribution and attestation CI](https://github.com/geomichelon/AISEEU/actions/runs/50692616810) passed.
- [x] Verify public release URL, tag, checksum, archive attestation and Homebrew install/test ([tap CI](https://github.com/geomichelon/homebrew-tap/actions/runs/50693758101)); publish the [formula](https://github.com/geomichelon/homebrew-tap/blob/main/Formula/aiseeu.rb).
- [x] Publish the [binary-only Homebrew Cask](https://github.com/geomichelon/homebrew-tap/blob/main/Casks/aiseeu.rb) and pass [Cask acceptance CI](https://github.com/geomichelon/homebrew-tap/actions/runs/50696640108) (release verification, installation, version, offline demo, examples, uninstall).
- [ ] Confirm installation on a Mac with no current Xcode; the standard CI runner has developer tools installed.
- [ ] Confirm public tap installation on a clean end-user Mac and complete live provider, authenticated agent, real staging pilot and independent review gates. Experimental alpha publication is a maintainer decision, not proof of completed acceptance or a stable release.

## Alpha.3 — adopter experience and local connector evolution

See [Universal Connector Engine](docs/development/UNIVERSAL_CONNECTOR.md) for the bounded mapped driver, media counters, offline previews, hub, optional macOS Keychain lookup and changed-path discovery. Live provider acceptance, automatic incremental checkpoints and full release readiness remain separate gates.

[Issue #30](https://github.com/geomichelon/AISEEU/issues/30) records the first authenticated Connector Builder smoke session and its limitations. Manifest generation, structural validation and synthetic contract testing succeeded; no actual provider connection or staging acceptance was performed.

- [ ] Apple Developer ID signing/notarization and final-artifact attestations; validate Gatekeeper on a clean Mac. See [maintainer setup](docs/development/APPLE_NOTARIZATION.md).
- [ ] Field-specific manifest errors and public credential naming rules; repair native/local MCP status scope and Replicate usage/help.
- [ ] Native Rust Replicate connector with explicit scope membership, bounded read-only retrieval, independent lifecycle/timing metrics, and known/unknown pricing coverage. No consumer backend changes or deployment required.
- [ ] Versioned multimodal evidence (verified media and compute units; separate estimates and billed amounts).
- [ ] Declarative HTTPS JSON mapping, pagination, filtering and aggregation with bounded operators; sanitized sample conformance test and independently approved live read-only validation.
- [ ] Local Connector Hub, guided setup, credential guidance and OS-managed secrets, explicit sync approvals and clear connectivity states.
- [ ] Incremental project discovery and source/window-aware history with bounded checkpoints.

All are Community targets; progress requires review and CI, with live authorization and end-user acceptance tracked separately. Keep the existing alpha.2 package immutable.

## Alpha.4 — visual Community workflow

First development slice (requires CI and review; not a published release):

- [ ] Searchable connector list with category, saved state, credential variable name and selection-based terminal plan.
- [ ] Searchable AI Model Registry built from named observed evidence; preserve source, window, group dimensions, missing metrics and cost semantics.
- [ ] Add Connector form using the Rust manifest templates; map JSON pointers, scope, bounded pagination, status and optional multimodal counters; preview and export a draft.
- [ ] Existing CLI/MCP validation and redacted sample preview; explicit installation and sync; read-only paginated model registry tool.
- [ ] Community browser and MCP acceptance on a real existing project.

Live workspace development slice (CI and real browser/provider acceptance required):

- [ ] Opt-in loopback server, random session capability, Host/Origin checks, bounded typed requests and single-operation lock.
- [ ] Native non-secret settings forms, explicit local credential preflight and approved per-connector sync (Google billing remains terminal-only).
- [ ] Custom manifest import, visual fields, structural validation, sanitized sample preview and explicit local installation.
- [ ] Existing evidence/model registry and paging in the same workspace.

Discovery and local access increment (candidate; verify CI and independent review):

- [x] Automatic committed-manifest scan on live Hub entry and explicit rescan;
  display dependency evidence, source mapping and coverage independently of saved state.
- [x] Explicit review path from detected source to configuration; no automatic
  activation, provider request, credentials read or model-usage claim.
- [x] Four local capability roles: owner/admin (approved management), developer
  (draft/validate/preview), viewer (read-only); deny disallowed HTTP operations
  before dispatch; validate cross-session and role-escalation rejection.
- [x] Bounded committed-code literal model references with file/line evidence
  and coverage, displayed separately from observed groups
  ([CI](https://github.com/geomichelon/AISEEU/actions/runs/50926169995)).
- [ ] Large committed-tree model discovery: expanded bounded scan and production-first
  ordering and explicit Go string-to-string model alias mappings; verify synthetic
  regression in CI and real-project acceptance.
- [ ] Local project member credential mode: owner-issued, expiring random bearer
  credentials, hashed persistence, role changes, rotation/revocation, distinct
  owner/admin permissions, scope binding and private operation audit. Candidate
  requires CI, threat review and real local acceptance.
- [ ] Shared multi-user service authorization: authenticated external principals,
  membership, invitation and revocation across devices, project-scoped policy,
  least privilege, tamper-resistant audit and consistent enforcement across every
  shared CLI/MCP/API front door. Local project credentials are not verified
  human identities or OS-level isolation.
- [ ] Provider availability/catalog, custom or dynamically resolved model IDs,
  and correlation of code references to observed telemetry (not inferred).

The connector discovery and local capability increment passed
[foundation CI](https://github.com/geomichelon/AISEEU/actions/runs/50923293605)
at commit `bd57b7f`; independent review, live provider and release gates remain.

Next increment:

- [ ] Native OS-managed credential enrollment and connector disable/re-enable lifecycle; independent review of the loopback security design.
- [ ] Full browser end-to-end acceptance, live scoped provider tests, improved progress/cancellation and direct Google query cost approval.
- [ ] Provider catalog availability and committed-code detected model IDs as distinct evidence classes, never inferred from usage.
- [ ] Community connector registry with versioned manifests, licensing, security review and explicit installation; multi-project Pro and Okovia Cloud remain future products.

## Alpha.5 — Intelligent Discovery & Correlation (development)

First candidate: [Model intelligence contract](docs/development/MODEL_INTELLIGENCE.md).
The alpha.5 increment is a candidate for the experimental source-build formula after exact-revision CI and tap acceptance. The binary Cask, attested archive and production gates are separate.

- [ ] Exact case-sensitive provider/model joins of committed literal references and
  validated activity groups, preserving source boundaries and revision scope; require
  synthetic tests and CI. Identity is not execution, causation or callsite cost.
- [ ] Bounded, opt-in reviewed local provider catalog snapshot with explicit scope and
  capture timestamp. Membership is not live availability or entitlement.
- [ ] Native read-only listing candidate: OpenAI, Anthropic, Gemini Developer API
  and Replicate public catalog, explicit opt-in, bounded pagination and response
  projection; mock contract and offline CLI acceptance required.
- [ ] Real provider acceptance, verified account context where supported, retry
  policy/rate-limit handling and independent security review (not proven by mocks).
- [ ] Dynamic environment-reference candidate: Go/Python/JS/TS lexical hints and
  opt-in reviewed model-only mappings scoped to committed revision; offline acceptance.
- [ ] Review the [alpha.7 discovery candidate](docs/alpha7/README.md) for structured
  configuration, gateway candidates and owner-reviewed custom identities.
- [ ] Multi-callsite inventory candidate: explicit committed markers, one validated
  runtime source, attempt/cost/latency metrics, ambiguous and runtime-only partition,
  bounded evidence previews; synthetic and selected-file acceptance required.
- [ ] Deterministic recommendation review candidate: exact selected-file matches,
  bounded retry/failure/latency/cost rules, explicit coverage and validation plans;
  synthetic acceptance required. No automatic model selection or code changes.
- [ ] Offline recommendation validation candidate: SHA-256 reference to a reviewed
  recommendation, paired equivalent-workload projection, fixed no-regression
  policy, explicit insufficient/refuted/supported benchmark states; synthetic
  acceptance required. Real benchmark provenance remains owner-reviewed.
- [ ] Real deployment identity verification, project-wide marker coverage,
  equivalent-workload benchmark and owner-reviewed recommendation validation.
- [ ] Opt-in private intelligence projection; configured project MCP and role-gated
  live dashboard pagination for callsites, model identity, review and benchmark validation.
  Synthetic acceptance required; source/benchmark freshness and real agent workflow remain separate.
- [ ] Staging pilot (Archmazing), independent security
  review, and signed/attested release candidate.

## Immediate release priority: unified Community experience

Freeze new provider expansion for the alpha.2 packaging candidate. Keep the one-project
local dashboard, native connector flow, offline examples and agent access as the
first user journey. No Python, Rust or SQL toolchain is required for the prebuilt
user experience; contributor-only labs remain separate.

The candidate `1fe175ed1fc5e9beb8b47b74ef7e0e17ab613237` passed foundation, security, official MCP transport
and distribution CI ([distribution run](https://github.com/geomichelon/AISEEU/actions/runs/50655549872)).
A consolidated main-targeted revision must pass its own checks. Live provider
authorization, authenticated model turns, approved staging and release provenance
remain separate acceptance gates. Public Homebrew availability is established through the experimental alpha release and tested tap formula; end-user verification is still pending.

## Developer experience release gate

- [ ] Validate native connector management (Datadog and Google BigQuery first), interactive setup, explicit read-only synchronization, local reports and credential handling.
- [ ] Migrate remaining supported user-facing adapters from Python/SQL workflows to native Rust; keep legacy scripts as development fixtures only. Do not advertise a connector as native until verified.
- [ ] Add provider authorization/refresh and OS credential-store support without storing secrets in project config.
- [ ] Validate a Homebrew-distributed binary on supported hosts with no user-installed Python or Rust; simplify quick start and examples.
- [ ] Validate shared CLI/dashboard/MCP snapshots for local runtime, Datadog, Google Cloud billing, Langfuse, LangSmith, native OpenAI and Anthropic billing/usage. See [unified MCP](docs/development/UNIFIED_MCP.md) and [native OpenAI](docs/development/NATIVE_OPENAI.md); live provider and client tests remain separate.

## High-priority integrations (parallel review increment)

- [ ] Validate native Anthropic Analytics beta workspace sync, separate cost/usage sections and live authorization ([contract](docs/development/NATIVE_ANTHROPIC.md)).
- [ ] Validate the implemented Cloudflare AI Gateway reference projection and CLI/MCP/dashboard integration in CI, then authenticate against staging; verify sampling, query coverage and estimate basis before OTLP trace correlation ([guide](docs/development/CONNECTOR_BUILDER.md)).
- [ ] Validate Community Connector Builder v1 manifest/snapshot contract, MCP template/validation tools, explicit CLI install and scoped HTTPS sync; verify in CI and real Codex/Claude turns.
- [ ] Add connector update/removal, richer declarative mappings, authentication lifecycle and reviewed community catalog only after v1 acceptance.

- [ ] Verify offline LangSmith and LiteLLM projected-record adapters, explicit per-attempt scope, privacy, replay and mixed-source rejection.
- [ ] Validate LangChain/LangGraph direct OpenTelemetry setup in a real staging workload without requiring LangSmith.
- [ ] Add authenticated read-only LangSmith and LiteLLM API connectors against reviewed current contracts.
- [ ] Verify the initial offline Google Cloud Billing / BigQuery aggregate reconciliation CLI, reviewed query template and synthetic CI ([contract](docs/development/BIGQUERY_BILLING.md)); validate real approved Archmazing scope, windows, price basis and coverage separately.
- [ ] Verify the OpenAI Costs/Completions Usage projection, optional GET-only extractor, Rust reconciliation and synthetic CI ([contract](docs/development/OPENAI_BILLING.md)); real authorized project staging remains separate.
- [ ] Verify the Anthropic Usage and Cost Analytics beta projection, bounded optional GET extractor, freshness and decimal-cent validation, Rust reconciliation and synthetic CI ([contract](docs/development/ANTHROPIC_BILLING.md)); approved live staging remains separate.
- [ ] Verify the Replicate prediction allowlist, bounded optional GET extractor, Rust performance and explicit pricing projection ([contract](docs/development/REPLICATE_PREDICTIONS.md)); validate real workload and billable units separately.
- [ ] Verify offline Azure / Microsoft Foundry MCA ActualCost projection and reconciliation ([contract](docs/development/AZURE_MCA_BILLING.md)); validate real exports, Azure Monitor and deployment attribution separately.
- [ ] Verify offline AWS CUR 2.0 / Bedrock billing projection and reconciliation ([contract](docs/development/AWS_CUR2_BILLING.md)); validate live Athena, CloudWatch model metrics and billing attribution separately.
- [ ] Add authenticated read-only BigQuery extraction and aggregate evidence through MCP. Keep billed amounts separate from estimated per-attempt attribution.
- [ ] Verify offline Promptfoo v3 quality-result projection, independent Rust reporting and paired equivalent-test outcomes ([contract](docs/development/PROMPTFOO_EVALUATION.md)); validate real evaluations, cross-run regression, quality gates and MCP exposure separately.
- [ ] Verify offline Phoenix/OpenInference trace and annotation projection, same-span quality coverage and replay/source isolation ([contract](docs/development/PHOENIX_OPENINFERENCE.md)); validate real Phoenix export and stored evidence linkage separately.
- [ ] Verify offline AWS CloudWatch / Azure Monitor operational metrics snapshots as separate aggregate evidence ([contract](docs/development/CLOUD_OPERATIONAL_METRICS.md)); validate real query exports and workload identity before MCP exposure. No per-attempt inference.
- [ ] Design scoped read-only MCP billing and quality evidence exposure after connector contracts are validated.

## Integrated alpha.2 candidate

- [x] Consolidate candidate source, multilingual analysis, external telemetry import and approval-gated instrumentation workflow in one review branch.
- [x] Verify combined CI and native distribution on candidate `23d32ca0874f600f9f40bb4e595e1138feafebeb` ([distribution CI](https://github.com/geomichelon/AISEEU/actions/runs/50459870684)); temporary Homebrew tap tested on macOS ARM64.
- [x] Document prebuilt Homebrew review installation and public tap handoff (no public release yet).
- [x] Create [geomichelon/homebrew-tap](https://github.com/geomichelon/homebrew-tap), stage an exact review-only formula and prepare the manual release-validation workflow (tap commit `c1ddbf64342347a64d774932c1572e2be5159a2b`).
- [x] Verify the refreshed candidate `f5ab6233a41627e9dbb96a6e0e91956cef6a28e6` across all four CI workflows ([distribution CI](https://github.com/geomichelon/AISEEU/actions/runs/50461172239)).
- [ ] Publish approved release/formula and validate public install on a clean Mac.
- [ ] Validate authenticated Datadog and Langfuse contracts against approved staging data; validate real Claude Code and Codex model turns.
- [ ] Complete a real before/after pilot and owner release approval; publish checksummed GitHub assets and Homebrew formula only after release gates.

## Multilingual instrumentation increment

- [ ] Verify source-cost report across explicit reviewed markers; link runtime attempts, latency and estimated cost to a committed location. Retry/timeout policy location and MCP exposure for non-Go reports remain separate gates.

- [ ] Verify optional Tree-sitter invocation preview for Python, TypeScript, JavaScript, Java, Swift and C# on all distribution targets; retain conservative review semantics and validate per-language correlation before enabling it.

- [ ] Validate the language-neutral adapter registry and conservative Python, TypeScript/JavaScript, Java, Swift and C# lexical preview adapters; see [Multilingual Instrumentation](docs/development/MULTILINGUAL_INSTRUMENTATION.md).
- [ ] Expand non-Go structural parsing, provider binding, retry/timeout evidence and end-to-end correlation against approved real applications. Preview hints are not source correlation.

## Assisted instrumentation increment

- [ ] Validate the Go Instrumentation Advisor: committed marked/unmarked invocation locations, bounded file selection, lexical telemetry hints, required attribute checklist, source/revision scope, no-write review plan and agent handoff. See [Instrumentation Advisor](docs/development/INSTRUMENTATION_ADVISOR.md).
- [ ] Validate a real reviewed Archmazing staging instrumentation change and equivalent behavior with fake/approved workloads.
- [ ] Design separately approval-gated patch generation, rollback, and validated exporter setup; no automatic edits or vendor imports in this increment.

## Existing-project adoption increment

- [ ] Validate the new read-only discovery and dry-run/apply onboarding path on CI, including strict coverage, provider dependency hints, safe source selection and no overwrite. See [Discovery & Onboarding](docs/development/DISCOVERY_ONBOARDING.md).
- [ ] Validate real Archmazing staging compatibility and expand rules based on observed gaps rather than inferring runtime instrumentation.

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

These are proposed milestones, not complete releases. Development branches contain a tested foundation and an experimental OTLP/HTTP receiver with optional SQLite persistence and local configurable price estimates; see [foundation](docs/development/FOUNDATION.md) and [receiver contract](docs/development/OTLP_RECEIVER.md). AISeeU is an evidence integration layer, not an inference gateway: production requests remain direct or use the customer's existing gateway. Optional adapters reuse existing telemetry under customer-owned observability accounts (BYOO); external subscriptions and model accounts (BYOK) remain customer-funded. No external tool subscription or LLM is required for deterministic local analysis. No fixed date is promised; v0.1 can be split into alpha iterations, and later milestones can be adjusted based on evidence. A billing connector is not mandatory for v0.1. Python bindings, Node, Swift and native wrappers are not prerequisites for the first finding.

## v0.1 — Retry & Cost Intelligence

### Phase A: discovery and minimal Rust workspace
- [ ] Inventory pilot telemetry, exact source revision, Go invocation/retry patterns, actual model billing units and existing margin report.
- [ ] Define approved staging evidence and data-sharing boundary; create synthetic fixtures; no private source or actual client records in this repository.
- [ ] Create Rust workspace, CLI composition, domain entities and versioned schemas; establish source port/provenance boundary without implementing third-party connectors.
- [ ] Select and pin Rust toolchain, SQLite adapter, OTLP/HTTP library, Go tree-sitter grammar, MCP library candidates and declared client support; verify licenses.

### Phase B: telemetry and economics
- [ ] Local OTLP/HTTP traces receiver, configurable loopback, bounded input, redaction and explicit project scope.
- [ ] Normalize operation/attempt, trace context, duration, timeout/error, cost usage, feature, model, deployment revision and callsite metadata.
- [x] Implement bounded, single-project/revision SQLite storage, atomic replay deduplication, restart recovery and normalized runtime snapshot port (development increment).
- [ ] Add missing-field reasons, sampling/coverage, retention policy and production storage hardening.
- [x] Implement configurable versioned price catalog, checked micro-USD token/image estimation, explicit coverage and read-only CLI (synthetic development verification).
- [ ] Verify real Gemini billing profile, resolution, usage and date-specific rates against authorized Archmazing staging evidence; additional providers and invoice reconciliation remain gated.
- [ ] Aggregate observed attempts, retries, timeout-related retries, costs and p50/p95 where supported.

### Phase C: source analysis and correlation
- [x] Implement narrow Go tree-sitter rule v1 over explicitly selected committed blobs, explicit callsite marker, loop and timeout syntax candidates; reject ambiguity and stale revision (synthetic increment).
- [ ] Validate real Go provider invocation/wrapper/fallback patterns with authorized pilot source; expand rule coverage based on evidence.
- [x] Implement initial scoped source/runtime/price correlation CLI and synthetic golden case; no finding for missing/ambiguous/incomplete source links.
- [ ] Verify source mapping and actual retry semantics on authorized staging workload.
- [ ] Implement retry-cost finding with stable evidence refs, cost source, coverage, confidence reasons and limitations.
- [ ] Provide conservative candidate action and baseline/candidate validation plan; do not claim savings when not measured.

### Phase D: CLI, reports and MCP
- [ ] Verify the new [existing-project onboarding](docs/development/ONBOARDING.md): private scoped initialization, bounded manifest discovery, doctor, explicit callsite configuration, configured reports/MCP and opt-in client registration in native CI.
- [ ] Measure time to first useful finding on an authorized existing project; broaden discovery, safe multi-revision workspace management and exporter setup based on real evidence.
- [x] Schema-versioned JSON and human-readable Markdown from one read-only snapshot (alpha).
- [x] Local read-only STDIO MCP tools list_findings, get_finding, list_evidence, get_evidence, get_project_health and get_report (synthetic protocol smoke).
- [x] Add pinned official CLI transport acceptance workflow (synthetic fixture; check CI for outcomes).
- [x] Verify official Codex tool discovery and direct report call, and Claude Code stdio connection (credential-free Linux CI, run 50135487290).
- [ ] Verify the persistent synthetic acceptance fixture, post-session integrity and tamper rejection on each distribution target (see CI).
- [ ] Execute the [alpha acceptance protocol](docs/development/ALPHA_ACCEPTANCE.md) and complete the private acceptance record; authenticated Codex and Claude Code model-driven sessions, platform compatibility and broader security review remain open.
- [ ] Smoke-test Codex and Claude Code, clean stdout, project authorization, payload limits, cancellation and no source mutations or paid operations.
- [x] Implement CI-only native candidate packaging, checksum, extracted-binary smoke and local Homebrew installation workflow (check CI for outcomes).
- [ ] Document actual support matrix and approve public binary distribution. See [release plan](docs/development/RELEASE_PLAN.md).

### Phase E: prove the loop
- [x] Reproduce the synthetic golden retry-cost finding via actual loopback OTLP, SQLite, catalog and committed Go fixture; test stale revision, replay and dirty checkout isolation.
- [ ] Expand the golden matrix for additional policy patterns and pilot-specific negative cases before release.
- [ ] Validate the same rule on an approved Archmazing staging workload; reconcile comparison against existing margin report at available granularity, explain discrepancies and disclose missing coverage.
- [ ] Retrieve the finding in **both** Codex and Claude Code; review before implementing any code change.
- [ ] Run equivalent baseline/candidate workload under approved budget and quality criteria, record measured deltas. If no improvement is found, report it honestly. A refuted recommendation is a valid validation result.
- [x] Add automated dependency/advisory/license/source checks, inventory and security-policy review; harden SQLite permission checks (inspect CI for results).
- [ ] Complete independent security review, dependency notice and native linkage review, signing/provenance, privacy and release notes.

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

## Distribution evidence gate (alpha)

- [ ] Verify both native CycloneDX SBOMs, target-specific notices, embedded SQLite notice, native linkage and binary/lockfile hashes in Distribution CI.
- [ ] Independently review third-party obligations, toolchain/native dependencies and remaining risks.
- [ ] After maintainer approval on main, manually attest archive provenance and binary SBOM, and verify the attestations before any publication. This is not macOS notarization.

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

## Alpha.6 integration candidate

The candidate combines three reviewed scopes for joint testing on Ubuntu
x86-64 and macOS ARM64.

- A6-01, [connector lifecycle](docs/development/CONNECTOR_LIFECYCLE.md) from
  `feat/connector-lifecycle` (#38), preserves connector history and limits
  reconfiguration to compatible scopes.
- A6-02, [incremental discovery checkpoints](docs/development/INCREMENTAL_DISCOVERY_CHECKPOINTS.md)
  from `feat/incremental-discovery` (#36), supports explicit private persistence
  and bounded reuse of unchanged committed content.
- A6-03, [offline quality gates](docs/development/QUALITY_GATES.md) from
  `feat/ai-quality-gates` (#37), compares equivalent evaluation workloads using
  owner-reviewed evidence and thresholds.

Acceptance requires combined regression tests and independent security review.
Release approval remains separate. The workspace version, source formula and
binary Cask are unchanged.

## Alpha.7 extended model discovery candidate

[A7-01](docs/alpha7/README.md) builds on the accepted alpha.6 integration
branch. The [contract](docs/development/EXTENDED_MODEL_DISCOVERY.md) defines
bounded configuration discovery, ambiguous aliases, private assertions,
checkpoint behavior and prepared views for dashboard and MCP readers.
Review the [offline evidence](docs/alpha7/validation.md) and exact-SHA CI
before acceptance. Runtime attribution, a separately authorized project pilot
and any publication decision remain separate gates.
