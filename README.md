<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first AI and software engineering intelligence" width="100%">
</p>

# AISeeU Community

**One place to understand your AI applications.**

Connect your existing AI and observability tools. Inspect model usage, costs,
latency, errors, retries and code-linked evidence in a local dashboard or your
coding agent. Built in Rust, open source under Apache-2.0.

> **Alpha.2 preview — not yet a public Homebrew release.** The latest verified implementation is in [the Community review branch](https://github.com/geomichelon/AISEEU/pull/27); all four CI workflows passed for revision `266d31a6dfe71ae318c4772a65f7e59a12e10d9a`. The main branch does not yet contain the complete candidate. Real provider authorization and public release approval are still pending.

## Install AISeeU

### Homebrew (after public release)

On macOS 15+ with Apple Silicon and Homebrew:

```sh
brew install geomichelon/tap/aiseeu
aiseeu --version
aiseeu demo
```

To update after publication: `brew update && brew upgrade geomichelon/tap/aiseeu`.

**This public formula is not published yet.** No Rust, Python, SQL or model API key
will be required for the prebuilt binary and offline examples. Git is required for project initialization.

### Try the verified prebuilt preview now

Open the [successful distribution run](https://github.com/geomichelon/AISEEU/actions/runs/50595744797)
while signed into GitHub. Download **aiseeu-candidate-aarch64-apple-darwin** (macOS
15+, Apple Silicon) or **aiseeu-candidate-x86_64-unknown-linux-gnu** (Ubuntu 22.04 x86-64).
These are unsigned, temporary CI artifacts, not a release. They expire after seven days;
if unavailable, use a matching verified newer run or wait for the release.

Extract the downloaded ZIP into a fresh folder. In Terminal, navigate to the extracted
folder containing the tar.gz and its checksum. Mac example:

```sh
ARCHIVE=aiseeu-0.1.0-alpha.2-aarch64-apple-darwin.tar.gz
shasum -a 256 -c "$ARCHIVE.sha256" && tar -xzf "$ARCHIVE"
export PATH="$PWD/${ARCHIVE%.tar.gz}:$PATH"
aiseeu --version
aiseeu demo
```

On Linux use the corresponding archive name and `sha256sum -c`. Stop if the checksum fails.
The PATH change applies to this terminal session. Keep the entire extracted folder,
including the license/notices. Only use the trusted CI run; this checksum is not a
publisher signature. A [temporary Homebrew tap walkthrough](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/docs/development/HOMEBREW.md)
is also available for maintainers. No source build is required for the prebuilt preview.

## Try two complete example projects

Install AISeeU once, then download either ZIP. Each contains its own README,
application source and a small starter script. Extract the archive outside any existing
Git repository. Open Terminal inside the extracted project folder and run:

```sh
sh start.sh
aiseeu dashboard
```

| Project | What you can test | Download |
| --- | --- | --- |
| **Northstar Helpdesk** | Go code discovery, retry and timeout evidence, local cost estimates, reports, dashboard and MCP | [Download ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) · [File page](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip) |
| **Northstar Cloud Metrics** | Custom Connector Builder, Cloudflare reference, model-level costs and metrics, dashboard and MCP | [Download ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [File page](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip) |

If the direct download is blocked, open the file page and click **Download raw file**.
These are real ZIP archives, not links to directories. Both examples are fully synthetic:
no cloud account, provider credentials, real model requests, Go or Node.js compiler required.
The starter scripts initialize an isolated Git baseline and populate fictional evidence;
they refuse to overwrite an existing workspace. Review them before running.
Do **not** run provider sync on the fictional Cloud Metrics lab.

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
See the [Connector Builder tutorial](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/docs/development/CONNECTOR_BUILDER.md).

## Learn more

- [Example projects and ZIP files](downloads/README.md)
- [Architecture of the candidate](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/docs/architecture/ARCHITECTURE.md)
- [Roadmap](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/ROADMAP.md)
- [Native connectors](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/docs/development/NATIVE_CONNECTORS.md)
- [Experimental telemetry receiver](https://github.com/geomichelon/AISEEU/blob/feat/connector-builder/docs/development/OTLP_RECEIVER.md)
- [Advanced usage and contribution](https://github.com/geomichelon/AISEEU/blob/main/docs/ADVANCED_USAGE.md)
- [Releases](https://github.com/geomichelon/AISEEU/releases) · [Official Homebrew tap](https://github.com/geomichelon/homebrew-tap)

AISeeU is not an inference gateway, does not automatically change application code,
does not treat missing evidence as zero, and does not claim verified savings or final
invoice totals. Customer credentials remain local and prompts/responses are not retained
by the native evidence contracts. See [LICENSE](LICENSE).
