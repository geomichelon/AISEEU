<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first AI and software engineering intelligence" width="100%">
</p>

# AISeeU

**AI & Software Engineering Intelligence**

Understand what your AI applications cost, where they fail, how they perform
and what to improve — using evidence from your runtime and source code.

Apache-2.0 · Local-first · Rust · OpenTelemetry · MCP

> **Development preview.** The public Homebrew release is pending. The
> implementation is under review in stacked branches, including the [native connector candidate](https://github.com/geomichelon/AISEEU/tree/feat/native-connector-management). Do not assume that a
> published binary contains the native connector commands below.

[Quick start](docs/USAGE_TUTORIAL.md) · [Architecture](docs/architecture/ARCHITECTURE.md) · [Roadmap](ROADMAP.md) · [Advanced technical guide](docs/ADVANCED_USAGE.md)

## Install and try

Once the compatible public Homebrew release and formula are published:

```sh
brew install geomichelon/tap/aiseeu
aiseeu demo
```

Homebrew installs the native executable. No Python or Rust installation is
needed for the native runtime. For evaluation before the release, see
[review candidate installation](docs/USAGE_TUTORIAL.md#1-install).

## Use your own application

In a trusted Git repository:

```sh
aiseeu init
aiseeu discover
```

AISeeU creates a private local workspace and inspects committed source.
It does not automatically modify your application.

## Connect your sources — native candidate

Datadog:

```sh
aiseeu connector add datadog
aiseeu connector test datadog
aiseeu sync datadog
aiseeu connector report datadog
```

Google Cloud:

```sh
aiseeu connector add google
aiseeu connector test google
aiseeu sync google
aiseeu connector report google
```

The setup wizard collects non-secret configuration; credentials are supplied
through the user's approved environment/authentication workflow. Google
executes a built-in parameterized billing query against an approved view.
No manual SQL or Python scripts are necessary for these two native connectors.
Live provider validation and public distribution remain independent gates.

See the [quick start](docs/USAGE_TUTORIAL.md) for exact setup.
Other experimental connectors will migrate to this common native interface
incrementally. The [advanced guide](docs/ADVANCED_USAGE.md) documents their
existing workflows.

## What AISeeU analyzes

- Model costs, usage, latency, failures and confirmed retries.
- Revision-linked code evidence and measurable validation plans.
- Reviewed billing exports and evaluation evidence, preserving unknowns.
- Optional observability sources including Datadog and Langfuse.
- Codex and Claude Code through read-only MCP, without becoming an inference gateway.

The review candidate has adapters for OpenTelemetry, Google Cloud, OpenAI,
Anthropic, Replicate, Datadog, Langfuse, LangChain/LangGraph, LangSmith,
LiteLLM, AWS, Azure, Promptfoo and Phoenix. Availability and maturity differ:
only Datadog and Google are in this new native management slice; legacy
adapters remain experimental. Native MCP connector aggregation is planned.

## Examples

Start with `aiseeu demo` — synthetic evidence with no credentials or network.
No JSON files, Python scripts or downloads are necessary.

Optional contributor labs (not required for normal use):

| Example | Optional download |
| --- | --- |
| [Northstar Helpdesk](examples/northstar-helpdesk/README.md) | [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip) |
| [Northstar Cloud Metrics](examples/northstar-cloud-metrics/README.md) | [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip) |

If a direct download fails, open the GitHub file and click **Download raw file**.
The included JSON files are synthetic test data; users never need to edit them.

## Editions (product direction)

| Community | Pro (planned) | Okovia Cloud (planned) |
|---|---|---|
| Apache-2.0 local CLI/MCP and evidence | Advanced local optimization and automation | Organizational governance and collaboration |
| Planned local dashboard, one selected project at a time | Multi-project views, history and alerts | Shared cloud views |

The free CLI and MCP can still be used independently in multiple repositories.
The local dashboard remains planned. Pro and Okovia are not prerequisites.
Community does not require an AISeeU cloud account.

## Privacy

The native connector path uses customer-owned credentials and approved
read-only queries. No default prompt/response retention, no source upload,
no inferred costs from missing usage, no automatic paid model calls.
External services may incur their own usage/query costs.

[Contribute or report issues](https://github.com/geomichelon/AISEEU/issues) ·
[Apache License 2.0](LICENSE)

**Observe. Correlate. Improve. Verify.**
