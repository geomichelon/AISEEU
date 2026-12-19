# AISeeU Community — User Tutorial

**Two workflows: adopting AISeeU in an existing application and starting a new AI application.**

This tutorial targets the experimental **v0.1.0-alpha.1 Developer Preview** implementation at [source revision 492729ed1826c1bb8a9005b0904816392a9e877a](https://github.com/geomichelon/AISEEU/tree/492729ed1826c1bb8a9005b0904816392a9e877a). The default branch contains the project documentation; implementation is under development in [PR #1](https://github.com/geomichelon/AISEEU/pull/1). This tutorial is public documentation, not a declaration that the binary, tag or Homebrew tap has been published.

In this preview, "SDK" means a standalone local Rust CLI, an OTLP receiver and a read-only MCP server. It is not yet a Go/Python/JavaScript library that you import into your application, an inference gateway or a production telemetry collector. No AISeeU cloud account, model key or subscription is needed for local analysis. Your application and coding clients use their own accounts and may incur their own charges.

## 1. Install once, use in multiple projects

On a supported Apple Silicon Mac running macOS 15 or later, **after the public prerelease and public tap exist**, run:

~~~bash
brew install geomichelon/aiseeu/aiseeu
aiseeu --version
aiseeu demo
~~~

The expected version is `aiseeu 0.1.0-alpha.1`. Check [GitHub Releases](https://github.com/geomichelon/AISEEU/releases) and the [proposed tap](https://github.com/geomichelon/homebrew-aiseeu) first. If either is missing, do not run the Homebrew command; use the reviewed source or approved native artifact instead. Intel macOS and Windows binaries are not supplied by this preview. Approved Ubuntu 22.04 x86-64 native candidates are also supported; see [distribution and checksums](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/DISTRIBUTION.md).

### Source fallback (before public distribution)

In a separate directory from your application, use a trusted Git installation, the pinned Rust toolchain and native build tools:

~~~bash
git clone https://github.com/geomichelon/AISEEU.git aiseeu-preview
cd aiseeu-preview
git checkout --detach 492729ed1826c1bb8a9005b0904816392a9e877a
cargo build --release --locked -p aiseeu-cli
./target/release/aiseeu --version
./target/release/aiseeu demo
~~~

Use the absolute path to `target/release/aiseeu` instead of `aiseeu` throughout this tutorial if the binary is not on PATH, or install that exact reviewed build using `cargo install --path crates/aiseeu-cli --locked` from the checkout. For the preview source build, Rust 1.89 and the platform build tools must be correctly configured. Native candidates are unsigned; checksums detect corruption but are not proof of publisher authenticity.

The offline demo uses invented fixture prices and attempts. It is **not** a scan of the current application and incurs no inference charges.

## 2. Workflow A — adopt AISeeU in an existing application (recommended first)

You already have a Git repository, application code and model-provider integrations. Keep them. AISeeU does not require migration to another provider, framework or observability vendor, and it is not placed in the inference request path.

~~~mermaid
flowchart LR
  A["Existing application"] --> P["Existing AI providers"]
  A --> E["Approved staging OpenTelemetry exporter"]
  E --> R["AISeeU local OTLP receiver"]
  G["Existing committed Go source"] --> C["Evidence correlation"]
  R --> S[("Private SQLite")]
  S --> C
  B["Reviewed price catalog"] --> C
  C --> Q["CLI reports / read-only MCP"]
  Q --> D["Claude Code / Codex"]
~~~

### A1. Initial read-only discovery

In the existing project's terminal:

~~~bash
cd /path/to/your/existing/repository
git status --short
git rev-parse HEAD
aiseeu init --project myapp-staging
aiseeu doctor
~~~

No need to run Git init or create a new application. `init` requires at least one local commit. It discovers the Git root, pins HEAD, inventories committed Go/Python/Node manifest hints, checks for bounded OpenTelemetry dependency hints, and creates a private ignored `.aiseeu/` workspace with config and an empty scoped SQLite store. It won't overwrite a pre-existing or tracked workspace. It does not read secrets, install instrumentation, detect every provider, create a catalog, or reconstruct historical usage from code.

If `doctor` reports missing catalog/configuration or a missing finding, that is expected for a new workspace. Read the output instead of assuming an error or inventing data. Broad discovery, automatic provider detection, a standalone `aiseeu discover` command and one-click instrumentation are planned, not available in alpha.1.

### A2. Choose how to supply evidence

| Existing setup | What to do in alpha.1 |
|---|---|
| OpenTelemetry exporter | Reuse it for an approved staging stream if it can send the supported OTLP/HTTP protobuf attributes; retain existing destinations. |
| Datadog, Langfuse or another observability platform | Keep it. If your existing pipeline can produce a compatible, minimized staging OTLP stream, use that. Direct vendor imports/adapters are planned, not implemented. |
| LangChain or another framework | Keep it; manually map approved staging model-attempt spans to the supported contract when possible. No dedicated LangChain connector yet. |
| No observability | Start with a single approved callsite; add minimal staging instrumentation with your normal OTel SDK and exporter. |
| Historical production logs or invoices | Do not send them indiscriminately to the local receiver. Historical backfill and provider-bill reconciliation are not provided by this preview. |

### A3. Bind one committed Go callsite

Inspect the actual source and choose one model attempt in a supported retry loop. Add a marker only if the existing code genuinely matches the rule; if it does not, record a rule gap rather than changing logic to fake a finding.

The syntax below is a **synthetic example**, not the Archmazing implementation and not a complete provider integration:

~~~go
for attempt := 0; attempt < 3; attempt++ {
    attemptCtx, cancel := context.WithTimeout(ctx, 2*time.Second)
    // aiseeu:callsite generate
    err = client.GenerateContent(attemptCtx)
    cancel()
    if err == nil {
        return nil
    }
}
~~~

The exact reviewed commit must contain the marker. The alpha scanner recognizes a narrow set of selector names and requires the direct loop body and a single preceding context.WithTimeout. It cannot resolve cross-file wrappers or prove runtime causality. See the [Go scanner contract](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/GO_SCANNER.md).

If the code has to change, obtain approval, review and commit it first, then use the new committed revision for the workspace (see revision management below). The following example assumes `generate` is the actual unique marker and `internal/gateway.go` exists in that revision; replace both as necessary.

~~~bash
aiseeu configure --callsite generate --file internal/gateway.go
~~~

Copy an owner-reviewed price catalog to `.aiseeu/pricing.catalog`. Its format is pipe-delimited:

~~~text
aiseeu-pricing-v1|VERSION|PROVENANCE|VALID_FROM_EPOCH_MS|VALID_UNTIL_EPOCH_MS
PROVIDER|REQUESTED_MODEL|PROFILE|RESOLUTION|INPUT_USD_MICROS_PER_MILLION|OUTPUT_USD_MICROS_PER_MILLION|IMAGE_USD_MICROS_EACH
~~~

This is a schema template, not a valid real-price file. Use the correct billing SKU, region, units and interval for the actual provider agreement. Version every change. For token-only pricing, resolution and image price are `-`; image pricing requires observed image count, resolution and disjoint output text token count. Never copy the invented example rates into production analysis. Follow the [pricing contract](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/PRICING.md).

~~~bash
aiseeu scan
aiseeu doctor
~~~

### A4. Collect an approved staging workload

In terminal 1, from the initialized repository on a trusted host:

~~~bash
aiseeu ingest serve --listen 127.0.0.1:4318
~~~

In terminal 2:

~~~bash
curl http://127.0.0.1:4318/health
~~~

Configure the staging exporter's OTLP/HTTP protobuf destination to `http://127.0.0.1:4318/v1/traces` using the exporter-specific configuration. Use an unused loopback port, uncompressed protobuf and sanitized attempt spans. A container's loopback is not the host's loopback; do not work around this by exposing the receiver publicly. The alpha has no TLS/auth, is bounded and must not receive production traffic. Keep the existing observability pipeline and verify exporter fail-open behavior.

Each model-provider attempt needs explicit span attributes:

| Attribute | Value |
|---|---|
| aiseeu.project_id | Configured project ID, e.g. myapp-staging |
| aiseeu.revision | Full deployed commit ID (must match pinned HEAD) |
| aiseeu.operation_id | Stable pseudonymous logical operation ID |
| aiseeu.attempt_id | Unique pseudonymous provider attempt ID |
| aiseeu.callsite | Explicit committed marker ID, e.g. generate |
| aiseeu.retry_of_attempt_id | Prior attempt ID, only for an actual retry |
| aiseeu.outcome | Observed success, timeout or error, if known |
| gen_ai.provider.name / gen_ai.request.model | Observed provider and requested model |
| aiseeu.pricing_profile | Reviewed billing profile |
| gen_ai.usage.input_tokens / gen_ai.usage.output_tokens | Observed token counts for text billing |
| aiseeu.usage.image_resolution / aiseeu.usage.output_images / aiseeu.usage.output_text_tokens | Observed image bucket and applicable disjoint usage for image billing |

Do not include prompts, generated responses, images, secrets, personal information or customer identity. Optional values that are unavailable remain unknown, not zero. Use independent checks to confirm span acceptance (including partial-success responses), correct attempt IDs, scope and usage. See the full [OTLP receiver contract](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/OTLP_RECEIVER.md) for types, validation and limits.

Run only an authorized staging workload or a synthetic producer. Real model requests may cost money. Stop the receiver after collection; then run:

~~~bash
aiseeu analyze
aiseeu report --format markdown
aiseeu report --format json
~~~

The report addresses one selected Go callsite, observed attempt/retry evidence, partial estimated costs and a proposed verification plan. No finding is valid when evidence is absent or unsupported. It is not an invoice, historical cost reconstruction, broad model ranking or measured saving.

### A5. Archmazing pilot example

For an existing Archmazing checkout, use the actual path (for example, only if this is the correct local directory):

~~~bash
cd /Volumes/PortableSSD/archmazingweb
aiseeu init --project archmazing-staging
aiseeu doctor
~~~

Before adding instrumentation or running models, use the following discovery prompt in your coding agent:

> Inspect the existing Go model gateways, generation operations, retry/timeout policies, OpenTelemetry exporter and usage/pricing logic. Identify one staging-only Gemini image-generation callsite compatible with the AISeeU Go scanner and OTLP contract. Report exact file paths, the current revision, unsupported patterns and the minimal approved instrumentation changes. Do not modify application files, production settings, access billing accounts or execute model requests without approval.

Select the real source path and marker, use reviewed pricing, and perform A3–A4. Existing OpenAI and Replicate connections are not automatically imported or priced. Do not invent Archmazing metrics or assume compatibility simply because OpenTelemetry is installed.

## 3. Workflow B — start a new AI application

AISeeU does not scaffold an AI application. Create the application with your normal language and provider SDK. A greenfield project can design the evidence contract from the beginning instead of retrofitting it.

1. Create a Git repository and the initial application code using your normal tools. Choose one Go callsite for the initial alpha rule. Use the marker pattern in A3 only if the retry loop actually matches it.
2. Add OpenTelemetry to your application and define spans around each provider attempt, not just a whole HTTP request or chain. Explicitly link retries, keep one operation ID across its attempts, capture observed usage/outcome and use the exact deployed revision. Sanitize before exporting.
3. Review the pricing catalog against your chosen provider agreement and commit the source/instrumentation. Use the actual deployed revision in the producer.
4. Initialize AISeeU **after** the first committed source exists:

~~~bash
cd /path/to/your/new/repository
aiseeu init --project newapp-staging
aiseeu doctor
~~~

5. Configure the actual marked Go file and callsite, add the reviewed catalog, run the scanner, start the loopback receiver and execute a controlled staging workload following A3–A4.
6. Inspect the report, connect the agents in section 4, and validate any proposed changes before applying them.

### Runnable offline alternative: a complete synthetic new project

If you want to exercise the entire finding pipeline **without writing an application or calling any model**, the reviewed AISeeU source includes an isolated synthetic project generator. Use Python 3.11+ and the same preview binary as your source checkout. From the AISeeU checkout (not your own application's root):

~~~bash
BINARY="$(command -v aiseeu)"
# If using the source build instead, set BINARY="$PWD/target/release/aiseeu".
PRIVATE="$(mktemp -d)"
FIXTURE="$PRIVATE/session"
python3 tests/prepare_acceptance.py prepare --binary "$BINARY" --output "$FIXTURE"
python3 tests/prepare_acceptance.py verify --binary "$BINARY" --output "$FIXTURE"
~~~

Ensure BINARY points to the exact reviewed executable before running. The helper creates a new synthetic Git repo, SQLite store, catalog, real loopback OTLP test data, golden reports and explicit MCP registration commands. It does **not** create an initialized application workspace or register an MCP server automatically. Use the printed commands from the synthetic repo, check for name conflicts, and do not mix it with your existing repo's registrations.

Expected acceptance data: two observed attempts, one confirmed timeout-related retry, known estimated cost coverage 2/2, total estimate USD 0.200004 and retry estimate USD 0.100002. These are invented rates and synthetic observations, not actual provider charges. The separate `aiseeu demo` uses a different fixture. Follow the [acceptance protocol](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/ALPHA_ACCEPTANCE.md) to validate both authenticated agents and fixture integrity.

## 4. Connect Claude Code and Codex (both workflows)

Do this only after the configured workspace passes the relevant checks in section A. Install the official client CLIs separately and sign in via their normal login flows. No client credential belongs in the AISeeU config.

From the initialized application repository, preview the exact registrations:

~~~bash
aiseeu integrate claude
aiseeu integrate codex
~~~

If the generated commands and scope are correct, explicitly register:

~~~bash
aiseeu integrate claude --apply
aiseeu integrate codex --apply
claude mcp list
codex mcp list
~~~

The helper refuses an existing generated server name rather than overwriting it. Claude uses local project scope. Codex registration is user-level but pins the command to the absolute repository path and revision; avoid using that server from unrelated projects. Restart each client in the project and confirm the AISeeU connection and six tools. These commands register the MCP process; they do not execute a model turn. Authenticated agents may transfer allowed tool output to their provider and may incur client usage charges.

The read-only MCP tools are `list_findings`, `get_finding`, `list_evidence`, `get_evidence`, `get_project_health` and `get_report`. No arbitrary file writes, shell commands or paid model calls are supplied by AISeeU. The surrounding coding client still has its own permissions.

Use the same prompt in both agents:

> Use only AISeeU MCP tools. Retrieve project health, the retry-cost finding, the report and supporting evidence. State the exact source revision and code location, observed attempts, confirmed retries, timeout-related retries, cost-estimate coverage, known total and retry estimates, and limitations. If a field is unknown, say so. Propose a controlled baseline/candidate test that checks success, output quality, latency and estimated cost. Do not edit files, run application models or claim measured savings.

Check actual tool calls and compare responses with the CLI report. A connected server is not proof of authenticated agent reasoning. A reported finding is not proof that the proposed optimization works.

## 5. Maintain and update an existing integration

- **One install, many projects:** initialize a distinct workspace per authorized repository, not a new global binary per project.
- **Refresh evidence:** the MCP process holds a fixed startup snapshot; restart the client after new approved ingestion.
- **Revision changes:** stop the receiver and clients, remove the exact old generated registrations, preserve the private workspace outside the project in an approved private location (do not delete evidence), and initialize a fresh workspace for the new committed HEAD. Old evidence must not be relabeled or combined silently. Separate trusted worktrees can hold independent revision-scoped experiments.
- **Remove integration:** review the exact registration name; run `claude mcp remove NAME -s local` from the original repo or `codex mcp remove NAME`. Replace NAME with the exact name, and never remove unrelated integrations.
- **Update binary:** once the public tap exists, use `brew update` and `brew upgrade aiseeu`. Confirm the installed version, inspect version-specific compatibility and re-register when required. If using a source build, update to the next reviewed revision intentionally. Keep a backup before upgrades; automatic workspace migration across revisions is not supported.
- **Validate recommendations:** compare equivalent baseline and candidate workloads with independently reviewed limits for cost, success and quality; use separate revision-scoped evidence. Never treat estimated cost as actual invoices or a lower estimate as guaranteed savings.

## 6. Availability at a glance

| Capability | Alpha.1 preview |
|---|---|
| Install once and configure existing committed Git repositories | Implemented |
| Manifest hints, private workspace, doctor and explicit callsite setup | Implemented |
| Local loopback OTLP/HTTP protobuf ingestion, SQLite and cost estimation | Implemented for the restricted schema |
| Retry/cost/source correlation and JSON/Markdown reports | Implemented for a narrow committed Go pattern |
| Read-only Claude Code/Codex MCP registration and tools | Implemented; real authenticated sessions still require validation |
| Public Homebrew install | Conditional on the release and tap actually being published |
| Full automatic project discovery and instrumentation suggestions | Planned |
| Direct Datadog/Langfuse/LangChain integrations | Planned |
| Invoice reconciliation, broad model comparison, architecture and time/space complexity analysis | Planned |
| AISeeU Pro and Okovia Cloud | Future offerings; not required for Community |

See [existing-project onboarding](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/ONBOARDING.md), [reports and MCP](https://github.com/geomichelon/AISEEU/blob/492729ed1826c1bb8a9005b0904816392a9e877a/docs/development/REPORTS_MCP.md), [roadmap](../ROADMAP.md) and [architecture](architecture/ARCHITECTURE.md). The Archmazing pilot, independent security/license clearance and production readiness are not established by the tutorial.

**Observe. Correlate. Improve. Verify.**
