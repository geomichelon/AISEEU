# Getting started with AISeeU

> This guide describes the [unified Community review candidate](https://github.com/geomichelon/AISEEU/pull/21). The compatible public Homebrew release is pending. Do not run the new commands against an older binary. For the existing development build, see [advanced installation](ADVANCED_USAGE.md#1-install-once).

## 1. Install once

After the release:

```sh
brew install geomichelon/tap/aiseeu
aiseeu demo
```

The demo uses synthetic evidence. Nothing to download or configure separately.

## 2. Connect your own application

Open a terminal at your trusted Git project (with at least one commit):

```sh
aiseeu init
aiseeu connect
```

Choose Datadog, Google Cloud, Langfuse Cloud or LangSmith Cloud from the menu in the corresponding review candidate. Repeat to add another source.
The wizard asks for the provider's approved scope. It does not store credentials.
Use your own authorized credentials via your existing credential manager or shell
environment:

| Source | Credential names | Provider setup |
| --- | --- | --- |
| Datadog | `DD_API_KEY`, `DD_APP_KEY` | Approved region and staging environment with explicit AISeeU attempt metadata |
| Langfuse Cloud ([review increment](https://github.com/geomichelon/AISEEU/pull/22)) | `LANGFUSE_SECRET_KEY` | Authorized Cloud region, project ID and environment; existing generation data |
| LangSmith Cloud ([review increment](https://github.com/geomichelon/AISEEU/pull/23)) | `LANGSMITH_API_KEY` | Authorized US/EU region, workspace UUID and tracing project UUID |
| Google Cloud billing | `AISEEU_GOOGLE_ACCESS_TOKEN` | Short-lived OAuth token and approved BigQuery billing view, service and query byte cap |

If you already use the Google Cloud CLI, you can obtain an authorized short-lived
token with `gcloud auth print-access-token` and put it in the indicated environment
variable. No automatic OAuth login/refresh or keychain storage yet. Do not paste
secrets into an AI chat or commit them.

## 3. Sync, analyze and view

```sh
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

Sync imports the preceding hour from configured native sources. Google billing
queries may incur costs and require confirmation. The dashboard is a private
HTML snapshot for the selected project; on macOS it opens in your browser.
Elsewhere, open the path printed by the command. Rerun to refresh.

Langfuse Cloud supplies observed generation counts, latency, reported token and positive cost coverage. No additional code instrumentation is needed to read existing generations; no individual code attribution or retry count is inferred.

LangSmith Cloud shows existing LangChain/LangGraph run counts, reported status, latency, and LLM-only token/cost coverage. Parent workflow costs are excluded from cost totals; no new application instrumentation is required to read existing traces.

AISeeU reports the observed evidence, including gaps. Runtime estimates require
a reviewed price catalog; code-linked findings also require approved runtime
instrumentation and a selected callsite. The tool never adds overlapping sources
or estimated costs to billed costs. Use `aiseeu doctor` if evidence is missing.

## 4. Optional: use with your coding assistant

Once a detailed code/runtime report is configured, preview the MCP setup with
`aiseeu integrate claude` or `aiseeu integrate codex`. Review the registration
and repeat with `--apply`, then restart the client. MCP currently exposes the
existing detailed report, not the unified dashboard.

Ask: "Use AISeeU evidence to identify retries, costs and improvements that can
be measured. Do not modify my code."

[Advanced provider setup and instrumentation](ADVANCED_USAGE.md) · [Optional contributor-only labs](../downloads/README.md)
