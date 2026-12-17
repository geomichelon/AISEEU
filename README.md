<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — a local-first engineering intelligence platform connecting model telemetry, software architecture, and evidence-driven recommendations" width="100%">
</p>

# AISeeU

**AI & Software Engineering Intelligence**

Understand how your AI applications perform, what they cost, where they fail, and how to make them better — from the development tools you already use.

AISeeU is a local-first, Rust-powered project for AI observability, model evaluation, software architecture analysis, and evidence-driven engineering decisions.

> **Project status: early design and development.** This repository is being initialized. The capabilities, commands, and integrations described below are the planned architecture, not released or verified functionality. No installable SDK is published yet.

## Why AISeeU?

AI applications are more than their model calls. Their reliability, latency, cost, and quality depend on the entire software system: code, dependencies, data pipelines, retries, and model selection.

AISeeU aims to connect those signals in one engineering workflow:

- **Observe** model latency, usage, errors, retries, and estimated cost.
- **Compare** providers and models using equivalent workloads, quality criteria, and budgets.
- **Analyze** code dependencies, architectural risks, and time/space complexity hypotheses.
- **Recommend** improvements supported by traceable evidence, not unsupported AI guesses.
- **Verify** the impact of a change against a baseline before and after implementation.

## Planned Community 1.0

| Capability | Planned scope |
| --- | --- |
| Local SDK & CLI | Rust core, initial Python integration, portable reports |
| AI observability | Usage, latency, errors, retries, timeouts and cost attribution |
| Model adapters | OpenAI, Anthropic, Google Gemini; Replicate as an initial pilot adapter |
| Model evaluation | BYOK benchmarks, comparable datasets, cost and quality metrics |
| Architecture analysis | Initial Python scanning, dependencies, rule-based findings |
| Complexity & performance | Static hypotheses, opt-in profiling, regression comparisons |
| Recommendations | Evidence, confidence, trade-offs and validation suggestions |
| Reporting | Local HTML, Markdown and JSON output |
| CI/CD | Deterministic checks, baselines and configurable quality gates |
| MCP & agent skills | Local read-only integration with Codex and Claude Code |
| Security & privacy | Local storage, sanitized metadata, explicit export consent |

## Architecture

```mermaid
flowchart TD
    App["AI application"] --> SDK["AISeeU SDK / instrumentation"]
    App --> Providers["Customer's model providers"]
    Agent["Codex / Claude Code"] --> MCP["Local MCP server"]
    CLI["AISeeU CLI"] --> Core["Rust application core"]
    SDK --> Core
    MCP --> Core
    Repo["Approved project files"] --> Scanner["Static analysis / profiling"]
    Scanner --> Core
    Core --> DB[("Local SQLite")]
    Core --> Reports["Reports and evidence"]
    Core -. "Optional, consented metadata export" .-> Cloud["Okovia Cloud — future"]
```

The domain and application layers are separated from storage, provider SDKs, transport, and language bindings. Clean Architecture, versioned contracts, OpenTelemetry interoperability, and deterministic analysis are foundational principles.

The SDK observes applications without becoming a mandatory model gateway. A model call goes directly to the customer's provider. MCP exposes local, bounded engineering evidence to coding agents; it does not automatically observe all internal agent usage.

## Fit into your existing workflow

AISeeU is designed to complement the tools engineers already use, including Codex, Claude Code, and other compatible MCP clients.

1. Collect a baseline for the application and its AI workloads.
2. Ask your coding agent to inspect the relevant AISeeU findings through MCP.
3. Review proposed improvements and their supporting evidence.
4. Approve and implement changes using your normal development workflow.
5. Repeat tests and benchmarks to compare results before merging.

The planned MCP server is local and read-only with respect to source code and configuration. Coding agents and CI remain responsible for their own permissions and changes.

**Illustrative CLI design — not yet implemented:**

```bash
aiseeu init --mode local
aiseeu scan .
aiseeu report --period 7d --format html
aiseeu benchmark --dataset ./evals/tasks.jsonl --max-cost-usd 5
```

**Illustrative MCP configuration — requires a future AISeeU release:**

```bash
# Codex
codex mcp add aiseeu -- aiseeu mcp serve

# Claude Code (project scope)
claude mcp add --transport stdio --scope project aiseeu -- aiseeu mcp serve
```

## Product direction

| | Community | Pro (planned) | Okovia Cloud (planned) |
|---|---|---|---|
| Focus | Local engineering intelligence | Advanced local analysis | Organizational AI governance |
| SDK, CLI and local MCP | Planned core | Inherits Community | Optional integration |
| Model metrics, reports and benchmarks | Local | Advanced capabilities | Shared and aggregated |
| Architecture intelligence | Initial rules and evidence | Cross-repository analysis and simulation | Governance and service-level context |
| Operational model | Free, Apache-2.0 open source | Commercial local edition | Optional SaaS |
| Customer AI credentials | BYOK | BYOK | Customer-controlled integrations |

Community and Pro are intended to remain useful without a cloud subscription. AI inference and paid benchmarks use the customer's provider account or local hardware. The use of MCP with an existing coding agent does not require a separate AISeeU model subscription for local queries.

[Okovia](https://okovia.com/) is the planned organizational governance layer; the public AISeeU project does not depend on it.

## Roadmap

- [ ] Establish the Rust workspace, domain contracts, and architecture decisions.
- [ ] Implement local storage, SDK instrumentation, and reporting.
- [ ] Validate model adapters and controlled benchmarking.
- [ ] Implement static analysis, profiling, and evidence-based recommendations.
- [ ] Add local MCP tools and reusable agent workflows.
- [ ] Validate security, performance, packaging, and Community 1.0 acceptance.

## Privacy and trust

- Local-first processing; no mandatory account or cloud backend for Community.
- No collection of raw prompts, responses, or secrets by default.
- Explicit consent and cost limits for paid benchmarks.
- Findings distinguish measurements, hypotheses, and unknowns.
- MCP output is restricted to authorized project data; coding agents may process returned information according to their own service settings.
- Proposed changes remain subject to developer review and the project's CI policies.

## Contributing

The project is at its earliest stage. Architecture discussions, integration ideas, reproducible benchmarks, and contributions are welcome through [GitHub Issues](https://github.com/geomichelon/AISEEU/issues).

Please do not include API keys, private code, customer data, or unredacted traces in issues or examples.

## License

AISeeU Community is licensed under the [Apache License 2.0](LICENSE) (SPDX: `Apache-2.0`). The license applies to the contents of this repository; separate commercial AISeeU Pro and Okovia Cloud components are not included unless explicitly released under this license.

---

**Observe. Understand. Improve. Verify.**
