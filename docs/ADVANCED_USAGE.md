# AISeeU Community — start here

A hands-on tutorial for **new and existing projects**, with downloadable,
credential-free examples. All examples use fictional projects; none uses
customer source or telemetry.

**Availability (development preview):** the tutorial targets the exact
[alpha.2 source revision](https://github.com/geomichelon/AISEEU/tree/513e3d52813903ea4376c6326cf43088d37e6e47).
Its four PR workflows passed (Rust foundation, security/dependencies, official
MCP client transport and distribution candidate). The implementation is still
in stacked review branches, not a new public binary or stable release.
The default branch hosts documentation and downloadable example packs.
A passing transport check is not proof that an authenticated model session
retrieves and interprets real customer evidence.

## 1. Install once

Check [GitHub Releases](https://github.com/geomichelon/AISEEU/releases) and the
[official Homebrew tap](https://github.com/geomichelon/homebrew-tap). The intended
public installation, only once a compatible release and formula are published,
is:

```sh
brew install geomichelon/tap/aiseeu
aiseeu --version
```

Do not assume an older release has the commands in this guide. Until a
compatible public release is available, build the exact reviewed candidate on a
trusted macOS 15+ Apple Silicon or Ubuntu 22.04 x86-64 evaluation host, with Git,
Rustup/toolchain 1.89.0 and native build tools. Python 3.11+ is required for
example helpers. Rust dependencies may require downloads at build time.

```sh
git clone https://github.com/geomichelon/AISEEU.git aiseeu-preview
cd aiseeu-preview
git checkout --detach 513e3d52813903ea4376c6326cf43088d37e6e47
cargo build --release --locked -p aiseeu-cli
export PATH="$PWD/target/release:$PATH"
aiseeu --version
aiseeu demo
```

Expected version: `aiseeu 0.1.0-alpha.2`. The first demo uses invented
fixture data; no provider account or API key is needed.
Use the absolute binary path in a new shell or add the reviewed installation
to your own PATH. Install once; configure individual project workspaces.

The [native distribution procedure](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/DISTRIBUTION.md)
and [Homebrew candidate guide](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/HOMEBREW.md)
describe review artifacts, checksums, expiry and the temporary local tap.
These are not a published stable package.

## 2. Download and try an example

| Example | Download | Learn |
|---|---|---|
| Northstar Helpdesk | [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip) · [contributor lab](../examples/northstar-helpdesk/DEVELOPER_LAB.md) | Go callsite, OTLP replay, estimates, reports and MCP |
| Northstar Cloud Metrics | [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip) · [contributor lab](../examples/northstar-cloud-metrics/DEVELOPER_LAB.md) | AWS CloudWatch/Azure Monitor aggregate reports, missing vs zero |

Unzip into a private directory. Open each pack's README. The sample code,
Python scripts and JSON/price fixtures are also browsable as ordinary files.
The packs do not contain a binary or contact an AI model. Review source before
running it.

### Example A: retry-cost lab

From the extracted `northstar-helpdesk` folder, with the reviewed binary on PATH:

```sh
BINARY="$(command -v aiseeu)"
LAB=$(mktemp -d)
python3 prepare_demo.py prepare --binary "$BINARY" --output "$LAB/session"
python3 prepare_demo.py verify --binary "$BINARY" --output "$LAB/session"
cat "$LAB/session/expected.md"
```

It creates a separate committed synthetic repository with a fake Go invocation,
two generated OTLP attempts, a synthetic price catalog, private SQLite evidence,
and repeatable JSON/Markdown reports. No actual Go service is run. Optional
`go test ./...` exercises the fake Go retry logic separately.

| Evidence | Expected synthetic result |
|---|---|
| Attempts | 2 |
| Confirmed retries | 1 |
| Timeout-related retry | 1 |
| Known cost coverage | 2/2 |
| Estimated total | USD 0.200004 |
| Estimated retry cost | USD 0.100002 |
| Actual billing / verified savings | Unknown |

The helper prints exact MCP commands with absolute paths. Keep the golden
report outside the agent's project; never use the invented catalog as a real
provider price.

### Example B: aggregate cloud metrics

Follow the [Northstar Cloud Metrics walkthrough](../examples/northstar-cloud-metrics/README.md)
to normalize and report synthetic CloudWatch and Azure Monitor snapshots.
The reports retain known totals, maximum observed latency and per-series
coverage, without fabricating zeros or using aggregate metrics as individual
attempts. AWS and Azure latency semantics are distinct. No credentials required.

## 3. Use AISeeU with your existing application

Keep your current architecture, models, gateways and instrumentation.
AISeeU is an evidence layer, not an inference gateway.

From your trusted existing Git repository (with at least one commit):

```sh
git status --short
git rev-parse HEAD
aiseeu discover
aiseeu instrument --preview
aiseeu onboard --project myapp-staging
```

Discovery inspects committed source/manifests within bounds, not untracked
secrets. Provider hints are not proof of live usage. The preview makes no
code changes. Review the proposed scope and apply explicitly:

```sh
aiseeu onboard --project myapp-staging --apply
aiseeu doctor
```

This creates a private, ignored `.aiseeu/` workspace pinned to the current
Git revision. It will not overwrite an existing workspace. If Go selection is
ambiguous, select the actual committed marker and file:

```sh
aiseeu configure --callsite generate --file internal/gateway.go
```

Substitute your real marker and path; this is not a universal command. A
supported Go pattern needs a unique marker and matching retry/timeout syntax.
Go is the current structured retry rule. Python, TypeScript, JavaScript, Java,
Swift and C# have assisted review capabilities; structural support and marked
source-cost coverage differ by language. Do not invent a marker or change retry
behavior merely to satisfy the scanner.

Copy an owner-reviewed versioned price catalog to `.aiseeu/pricing.catalog`.
Follow the [pricing contract](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/PRICING.md).
Use actual contracted rates, unit, region/profile, validity and usage fields.
Missing data is unknown. Do not copy the sample price catalog into real projects.

### Collect staging evidence

```sh
aiseeu ingest serve --listen 127.0.0.1:4318
```

From a second terminal, check `curl http://127.0.0.1:4318/health`.
Configure an approved **staging** exporter separately for OTLP/HTTP protobuf
at `http://127.0.0.1:4318/v1/traces`. Keep existing destinations. The receiver
has no production auth/TLS; do not expose it publicly or redirect production
traffic. One span must represent one actual provider attempt, using these
explicit attributes:

| Attribute | Meaning |
|---|---|
| aiseeu.project_id / aiseeu.revision | Configured project and full deployed commit |
| aiseeu.operation_id / aiseeu.attempt_id | Logical operation, unique attempt |
| aiseeu.callsite | Actual committed marker |
| aiseeu.retry_of_attempt_id | Actual previous attempt, only when applicable |
| aiseeu.outcome | Observed outcome, not inferred |
| gen_ai.provider.name / gen_ai.request.model | Actual provider and requested model |
| aiseeu.pricing_profile | Reviewed billing profile |
| gen_ai.usage.input_tokens / gen_ai.usage.output_tokens | Observed text usage where applicable |

For image and other explicit billing fields, use the
[receiver contract](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/OTLP_RECEIVER.md).
Do not export prompts, responses, images, identity, credentials or arbitrary
attributes. Check rejected/partial OTLP responses. Without instrumentation,
source code alone cannot reconstruct costs, failures, retries or old telemetry.

After approved evidence arrives, use a second terminal in the project:

```sh
aiseeu doctor
aiseeu scan
aiseeu analyze
aiseeu report --format markdown
aiseeu report --format json
```

Review source scope, estimate coverage, unknown values, limitations and the
suggested validation. For no finding, do not assume no problems.

## 4. Start a new project

Start with the Northstar Helpdesk source files or your own Git repository.
Build the application as usual; AISeeU is independent of your provider.
Commit a clean initial source revision, then run the discovery/onboarding
commands from Section 3. Add only reviewed staging instrumentation, pin the
deployed revision and supply a real price catalog. Repeat when a new
revision is deployed. The downloadable lab's synthetic telemetry does not
automatically instrument new code.

## 5. Connect Codex or Claude Code

For the synthetic lab, use the absolute-path commands printed by the
helper, from `$LAB/session/repo`. First inspect `claude mcp list` or
`codex mcp list`; do not overwrite an existing `aiseeu-northstar` entry.
The helper performs no registration.

For an initialized real project, preview first:

```sh
aiseeu integrate claude
aiseeu integrate codex
```

With the relevant official client installed and after reviewing its
registration plan, explicitly apply only the desired integration:

```sh
aiseeu integrate claude --apply
# or
aiseeu integrate codex --apply
```

Claude registers locally for the project; Codex registration can persist at
user scope but is pinned to the selected project. Restart the selected
client in the correct project, and check its tool list and connection.
Never use another project's registration by accident.

Example request:

> Use only AISeeU MCP tools. Retrieve project health, the retry-cost finding,
> the report and its supporting evidence. Distinguish measured attempts from
> estimates and unknowns. Propose a controlled validation plan including
> success, quality, latency and cost coverage. Do not edit files, run shell
> commands, invoke application models or claim verified savings.

The current six tools are `list_findings`, `get_finding`, `list_evidence`,
`get_evidence`, `get_project_health` and `get_report`.
A broader cross-connector MCP Intelligence interface is planned, not included.
An authenticated client may consume its own subscription/API usage and send
the approved evidence to its service. Check actual tool calls and compare
against the local report; reconnect/restart after new evidence. For the lab,
run the `verify` helper again from the unpacked example after each session.

## 6. Explore additional integrations

Use only authorized exports, private directories and the exact source
revision's documentation. Optional vendor subscriptions and query charges
belong to the customer. Do not mix overlapping sources or treat billing
aggregates as per-attempt charges. Most new connectors are experimental.

| Integration | Review candidate workflow |
|---|---|
| Datadog / Langfuse | [Read-only observability import](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/OBSERVABILITY_CONNECTORS.md) |
| LangChain / LangGraph / LangSmith / LiteLLM | [Framework and gateway adapters](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/FRAMEWORK_CONNECTORS.md) |
| Google BigQuery billing | [Reconciliation](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/BIGQUERY_BILLING.md) |
| OpenAI / Anthropic | [OpenAI billing](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/OPENAI_BILLING.md) / [Anthropic billing](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/ANTHROPIC_BILLING.md) |
| Replicate | [Prediction estimates](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/REPLICATE_PREDICTIONS.md) |
| AWS / Azure | [AWS CUR](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/AWS_CUR2_BILLING.md) / [Azure MCA](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/AZURE_MCA_BILLING.md) / [operational metrics](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/CLOUD_OPERATIONAL_METRICS.md) |
| Promptfoo / Phoenix | [Promptfoo evaluation](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/PROMPTFOO_EVALUATION.md) / [Phoenix OpenInference](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/PHOENIX_OPENINFERENCE.md) |

## 7. Maintain, validate and remove

Compare equivalent baseline and candidate workloads with explicit quality and
success guardrails, p95 latency where supported, cost and coverage. Changes
require normal human review. Do not report guaranteed or verified savings from
an estimate. When HEAD changes, stop the receiver and clients, preserve the
previous private workspace and initialize fresh revision-scoped evidence.
No silent migration or relabeling is supported.

Remove only the exact registered server name you personally added:
`claude mcp remove NAME -s local` from its project or `codex mcp remove NAME`.
Archive private evidence according to your own retention policy. Never delete
or overwrite evidence automatically. Update the binary only to a reviewed
compatible version. The future Community local web dashboard, commercial Pro
and Okovia Cloud are planned, not required for this tutorial.

[Main README](../README.md) · [Roadmap](../ROADMAP.md) · [Apache-2.0](../LICENSE)
