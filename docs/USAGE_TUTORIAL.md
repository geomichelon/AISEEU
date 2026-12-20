# Start using AISeeU Community

AISeeU is a local-first developer tool for AI costs, performance, errors and
code evidence. Install it once, then configure each application independently.

> **Development preview.** The public Homebrew release and stable formula are
> still pending. The native Datadog and Google connector management increment
> is under review. Check the [release page](https://github.com/geomichelon/AISEEU/releases)
> for actual published versions.

## 1. Install

After the compatible public Homebrew release is published:

```sh
brew install geomichelon/tap/aiseeu
aiseeu --version
aiseeu demo
```

Homebrew installs the compiled Rust binary. You do not install Rust or Python
to use native connectors. To try the development candidate now, follow the
[review build instructions](ADVANCED_USAGE.md#1-install-once) for the existing
alpha.2 preview. The new connector commands require the native review branch
identified in the README; older builds do not contain them.

## 2. Start with any Git project

Open the terminal in your own project's folder (new projects need an initial
Git commit):

```sh
aiseeu init
aiseeu discover
```

AISeeU creates a private local workspace and inspects committed source. It
does not change your application or infer historical costs from code.

## 3. Connect your tools (native candidate)

### Datadog

```sh
aiseeu connector add datadog
aiseeu connector test datadog
aiseeu sync datadog
aiseeu connector report datadog
```

The wizard asks for your Datadog region and staging environment. Provide
`DD_API_KEY` and `DD_APP_KEY` through your local secret manager or environment.
Only approved spans with explicit AISeeU attempt metadata are imported.
Test checks local setup; sync makes the authorized API request.

### Google Cloud (BigQuery billing)

```sh
aiseeu connector add google
aiseeu connector test google
aiseeu sync google
aiseeu connector report google
```

Use an approved Cloud Billing export view; the wizard asks for the required
project, location, service and query byte cap. Supply an authorized short-lived
OAuth access token in `AISEEU_GOOGLE_ACCESS_TOKEN` from your approved login
workflow. If you already use Google Cloud CLI, its token can be passed to
the current shell with `export AISEEU_GOOGLE_ACCESS_TOKEN="$(gcloud auth print-access-token)"`.
No SQL file or Python script is necessary. The query may incur Google charges.
No automatic OAuth login/refresh or keychain storage is implemented yet.

Both native connectors default to the previous hour; report reads local
evidence. `aiseeu sync datadog --hours 24` selects a larger Datadog window.
Other connectors still use their review workflows; see advanced docs.
See the [native connector reference](https://github.com/geomichelon/AISEEU/blob/feat/native-connector-management/docs/development/NATIVE_CONNECTORS.md).

## 4. Generate a source-based report

For runtime/code findings, approve staging OpenTelemetry instrumentation and
a reviewed price catalog. Start the local receiver with
`aiseeu ingest serve`, collect approved attempt spans, then:

```sh
aiseeu analyze
aiseeu report --format markdown
```

For help with missing source selection or pricing, run `aiseeu doctor`.
Do not send production traffic to the development receiver. The detailed
setup is in [Advanced usage](ADVANCED_USAGE.md).

## 5. Use Codex or Claude Code

For an initialized project with a valid report configuration, preview the
desired MCP registration:

```sh
aiseeu integrate claude
# or
aiseeu integrate codex
```

After reviewing the registration, run the same command with `--apply`,
restart that client in your project, and ask:

> Use AISeeU to identify retries, costs, missing evidence and a measurable
> improvement. Do not modify code or claim verified savings.

The existing MCP reports local runtime/code evidence; new aggregate connector
reports are not yet exposed by MCP.

## 6. Try the built-in demo

```sh
aiseeu demo
```

No credentials, JSON files, Python, SQL or downloads. The report uses synthetic
attempts and estimates rather than actual charges.

Optional source-level contributor labs:

- [Northstar Helpdesk overview](../examples/northstar-helpdesk/README.md) — [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip)
- [Northstar Cloud Metrics overview](../examples/northstar-cloud-metrics/README.md) — [ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip)

If a ZIP link fails, open its GitHub file page and choose **Download raw file**.
The JSON files inside the labs are fictional provider responses, not configuration
or inputs required for normal usage. The AWS/Azure lab is a legacy developer
workflow; a native setup for those providers is not yet available.

The local web dashboard and the commercial Pro/Okovia editions are planned.
The Community CLI remains open source and does not require a cloud account.

[Advanced usage and connector contracts](ADVANCED_USAGE.md) · [Architecture](architecture/ARCHITECTURE.md) · [Roadmap](../ROADMAP.md)
