# Assisted Instrumentation — Go Advisor (development increment)

The advisor helps an engineer adopt AISeeU in an existing committed Go project. The [multilingual adapter increment](MULTILINGUAL_INSTRUMENTATION.md) extends the preview to other languages; only Go currently supports the structural rule described here. It does not apply code changes, run an agent, invoke a provider, install a dependency, modify retries/timeouts, or configure the exporter. It is usable **before** `aiseeu init`. It is a development increment, not a new public release or a production instrumenter.

## 1. Discover and preview locally

From a trusted local Git repository:

```sh
aiseeu discover
aiseeu instrument --preview
aiseeu instrument --preview --format json
```

For a large project or a known gateway, explicitly select the relevant committed files (example paths, substitute actual paths):

```sh
aiseeu instrument --preview --file internal/gateway.go
aiseeu instrument --preview --file internal/gateway.go --file internal/retry.go --format json
```

No workspace is needed. Use `--language go` to limit a mixed repository to the Go tree. By default, the advisor inventories the committed supported source tree and prioritizes paths containing gateway, retry, provider, llm or generat; at most 16 files are inspected. Explicit selection is supported for larger repositories. Only regular committed blobs with safe relative paths are inspected, not dirty or untracked files, symlinks or submodules. The plan carries the full HEAD SHA, file/blob IDs, source line and coverage. HEAD changing during inspection rejects the plan. The same Git and parser bounds apply (2 MiB tree, 256 KiB/file, 100,000 nodes, parser timeout), with a further cap of 256 invocation rows per plan. If an automatic candidate file is unavailable or exceeds a limit, coverage is partial; an invalid explicit file fails closed. If the total limit is reached, the report stops before the next file and marks coverage incomplete.

## 2. Read the evidence, not assumptions

- A supported selector such as GenerateContent, GenerateImage, GenerateImages, CreateChatCompletion or ChatCompletion is only a **candidate**. No binding to a real provider or runtime coverage is inferred.
- Unmarked candidates receive a suggested identifier for review; preserve the selected identifier across new revisions. Multiple candidates on one line, missing lexical block or duplicate linked marker among inspected invocations require manual review. Verify marker uniqueness across the application before insertion.
- Direct-loop and prior context.WithTimeout hints identify possible retry syntax. Do not introduce retries/timeouts to fit the scanner or equate a match with a real retry.
- Start, End and SetAttributes selector hints and exact allowlisted keys in attribute.String/Int/Int64 calls in the same lexical block are **not** proof of an OpenTelemetry tracer, span association, correct types, end timing, or a gap. Missing hints can be due to wrappers, aliases or instrumentation elsewhere.
- The required-key list is a checklist, not a claim that those keys are missing at runtime. Every invocation reports runtime instrumentation as unknown. No source snippets, receiver names, arbitrary attribute keys or literal values are emitted. A path/explicit marker can still be sensitive; review before sharing.
- An empty or partial plan cannot establish absence of AI calls or observability.

JSON schema: `aiseeu.instrumentation-plan.v1`. Markdown is the default and includes agent review instructions. The plan is deterministic for the same committed revision and selected files. No automatic patch, `--apply`, source write or MCP invocation is supported.

## 3. Use Claude Code or Codex to assist implementation

Generate the markdown plan and review it. Paste only the approved plan into your coding client along with:

> Inspect the cited committed revision and selected source locations. Verify the real provider attempt and existing OTel instrumentation, then propose a minimal staging-only patch following the AISeeU plan. Preserve behavior and use real attempt/usage data; omit unknown values. Review the patch and test approach with me before editing. Do not execute real provider calls, access production, change retries or export confidential data.

The agent may inspect its local source under your existing permissions; AISeeU does not contact either model. Review any client-side data processing separately. Agent edits are external, not AISeeU actions.

Use the [OTLP receiver contract](OTLP_RECEIVER.md) as the authoritative schema. The five required string attributes are project, full deployed revision, operation ID, attempt ID and callsite. A retry has an explicit parent attempt ID, with consistent operation/callsite. Measure outcome, provider, model, usage and approved pricing profile only when observed. Export sanitized attempt spans using uncompressed HTTP protobuf to the trusted local staging receiver. Preserve existing telemetry destinations and verify fail-open behavior. Do not redirect production.

A conceptual Go shape (illustrative; adapt to the existing app and its tracer, no new retry policy):

```go
// Inside the existing attempt boundary:
// Start one span, set the five explicit scope/identity string attributes.
// Use the existing call context and provider method; preserve behavior.
// aiseeu:callsite approved-id
// provider invocation here; exact supported selector must be reviewed.
// Set only observed usage/outcome, then end this attempt on all paths.
// Avoid deferring span End until the whole retry loop completes.
```

This is a review checklist, not a drop-in provider or exporter SDK. Add tests with a fake provider before any separately approved staging traffic: success, timeout/error/cancellation, explicit retry links, correct scope, no sensitive attributes, exporter failure and unchanged application semantics.

## 4. After approval and commit

The old plan references old source. Commit the reviewed change, re-run the advisor on the new HEAD, and initialize a new private revision-pinned workspace (archive any prior workspace; do not delete or relabel evidence).

```sh
aiseeu instrument --preview
aiseeu onboard --project myapp-staging
aiseeu onboard --project myapp-staging --apply
aiseeu doctor
```

If automatic source selection is not possible, use the existing explicit configure command after review. Add a real reviewed catalog and approved staging exporter before attempting report construction. See [Discovery & Onboarding](DISCOVERY_ONBOARDING.md) and [Existing-project onboarding](ONBOARDING.md).

## Validation and future work

Pure application tests cover suggested review actions and ambiguous markers. Parser tests cover unmarked calls, exact allowlisted keys, same-line ambiguity and fake strings. Native onboarding smoke exercises preview before init, committed-source isolation, scoped files, symlink/path rejection, privacy allowlist, JSON/markdown and no-write behavior. Existing scanner and report contracts are preserved.

Next: validate real Archmazing Go gateway shapes and exporter behavior with a dedicated approved staging pilot; extend typed/provider-specific rules only from evidence. Editable generated patches, rollback automation, automatic exporter setup, multi-language instrumentation, Datadog/Langfuse imports and a new distributed binary are outside this increment.
