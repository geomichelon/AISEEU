<p align="center">
  <img src="docs/assets/aiseeu-banner.svg" alt="AISeeU — local-first AI and software engineering intelligence" width="100%">
</p>

# AISeeU

**One place to understand your AI applications.**

Connect the tools you already use. Understand costs, model performance, errors,
retries and code evidence in one local project view. AISeeU is open source
(Apache-2.0), built in Rust, and designed to work alongside your existing stack.

> Development preview: the [unified Community experience](https://github.com/geomichelon/AISEEU/pull/21) is under review. The compatible public Homebrew release is not yet available.

## Getting started

Once the compatible release is available:

```sh
brew install geomichelon/tap/aiseeu
cd your-project
aiseeu init
aiseeu connect
aiseeu sync
aiseeu analyze
aiseeu dashboard
```

Install once, configure sources per Git project. No manual JSON, SQL or Python
scripts are required for the native workflow. Try `aiseeu demo` for synthetic
evidence without provider credentials or costs.

## What you see

- Models, observed attempts, failures, retries, latency and estimated cost coverage.
- Provider billing evidence, kept separate from runtime estimates.
- Code-linked recommendations when supporting evidence is available.
- A private browser dashboard for the selected project.

The current unified candidate covers local runtime evidence, Datadog and Google
Cloud billing. The [Langfuse Cloud increment](https://github.com/geomichelon/AISEEU/pull/22)
adds generation metrics, and the [LangSmith Cloud increment](https://github.com/geomichelon/AISEEU/pull/23) adds workflow/LLM run metrics to the same view. Both are under review. AISeeU is not an inference gateway: it does not replace your model
providers or observability tools. Customer-owned credentials stay local; external
services may charge for their own usage. No automatic code changes.

[Quick start and configuration](docs/USAGE_TUTORIAL.md) · [Roadmap](ROADMAP.md) · [Architecture](docs/architecture/ARCHITECTURE.md)

For contributors: [Advanced guide](docs/ADVANCED_USAGE.md) · [Optional developer labs](downloads/README.md) · [License](LICENSE)
