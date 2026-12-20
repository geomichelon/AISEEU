# AISeeU v0.1 foundation (alpha)

This is implementation scaffolding for the first vertical slice, not the completed v0.1 release. The original four-crate foundation is dependency-free and uses invented **synthetic** telemetry for the demo. The workspace now includes an experimental OTLP adapter with transport dependencies; see [OTLP receiver contract](OTLP_RECEIVER.md). The offline demo scans no real source, makes no model calls, requires no credentials, starts no network service, and no production integration or recommendation is verified.

## Quick start

From the repository root with the pinned Rust toolchain installed:

```sh
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo run --locked -p aiseeu-cli -- demo
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```

Expected synthetic results: three unique attempts, one confirmed retry linked to an observed timeout, two cost-known attempts, known estimated cost subtotal USD 0.020000, known confirmed-retry cost subtotal USD 0.010000. The third attempt has unknown cost. The fixture's price catalog and source locations are invented, not actual Gemini rates or Archmazing data. The cost subtotal is never the actual bill or guaranteed savings.

## Boundaries

- `aiseeu-domain`: normalized local evidence and exact USD micro-unit amounts; typed errors, scope and identifier validation. No external runtime.
- `aiseeu-application`: single-source evidence input port and deterministic retry-cost analysis. Same event replay is idempotent; conflicting events or attempts, mixed sources and revision/callsite mismatches are rejected. Missing retry parents stay unresolved; unknown cost is not zero.
- `aiseeu-infrastructure`: synthetic adapter with pre-attributed invented costs and source references, plus bounded memory and optional [SQLite storage](SQLITE_STORAGE.md). It does not estimate provider prices or scan Go yet.
- `aiseeu-cli`: composition root for `demo`, `ingest serve`, `--help` and `--version`.

The current source port is deliberately synchronous and single-source. This fixture is in the infrastructure crate rather than a standalone parsed fixture file. Real imports will need versioned wire formats, redaction, bounded streaming, sampling/coverage fields, source-aware identity, exact pricing and persistent snapshots. Multi-source deduplication is not implemented; rejecting overlap now prevents silent double-counting. The synthetic demonstration uses non-overlapping observed attempts and strict start/end ordering, not an inference of causality from timestamps.

The pinned Rust 1.89.0 / edition 2024 are engineering decisions for this foundation (raised to 1.89.0 for the patched bundled SQLite dependency); revisit toolchain/MSRV and dependencies with the architecture review. CI is configured to check the workspace, run tests and the demo, lint and verify formatting. A configured workflow is not itself evidence that CI has passed.

## Next incremental steps

1. Establish green compile/test/lint/format CI.
2. Validate the experimental OTLP receiver against the approved pilot exporter and its explicit attempt metadata; extend tested contract only when needed.
3. Validate the SQLite adapter and configurable [pricing engine](PRICING.md) with approved staging evidence and verified Gemini billing profiles.
4. Validate the new narrow [revision-aware Go tree-sitter rule](GO_SCANNER.md) with approved pilot code, then expand coverage and confidence.
5. Produce schema-versioned JSON/Markdown and read-only MCP; smoke-test Codex and Claude Code.
6. Validate the end-to-end finding and candidate test on authorized Archmazing staging evidence.

See the [roadmap](../../ROADMAP.md) for release gates. No v0.1 milestone has been marked complete based on scaffolding. Datadog, LangChain, Langfuse, first-party Agent, Pro and Cloud remain future work.
