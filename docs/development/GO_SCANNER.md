# Go Code Intelligence — go-retry-v1 (alpha)

The first narrow syntax rule uses tree-sitter in a dedicated Rust adapter. It scans only explicitly selected local Git blobs at a complete commit object ID (40 or 64 lowercase hex characters), never the mutable checkout. It does not build or execute Go code, call an AI provider, upload source, or modify the repository. Git must be installed. Use trusted, local, complete repositories; no cloning or remote source discovery.

## Instrument and commit

Example: [synthetic Go fixture](../../examples/go/retry.go).

```go
for attempt := 0; attempt < 3; attempt++ {
    attemptCtx, cancel := context.WithTimeout(ctx, 2*time.Second)
    // aiseeu:callsite generate
    err = client.GenerateContent(attemptCtx)
    cancel()
    if err == nil { return nil }
}
```

An authorized developer adds the standalone marker immediately above a supported selector invocation; the corresponding attempt span must carry `aiseeu.callsite=generate` and the exact deployed commit ID as `aiseeu.revision`. The marker is an explicit binding assertion, not automatic inference or proof. For first alpha, selector names are GenerateContent, GenerateImage, GenerateImages, CreateChatCompletion, ChatCompletion. The method name is only syntax, not proof of provider identity. The invocation and marker must share the same nearest block; for correlation that block must be the direct body of a for loop, and contain exactly one earlier `context.WithTimeout` call. Multiple call selectors on the marked line, duplicate markers within the selected files, absent timeout/loop, missing marker or syntax error produce no matched finding (syntax errors fail the scan). These rules do not resolve imports, receiver types, actual context propagation, aliases, dynamic dispatch, cross-file retry wrappers, fallback paths, or arbitrary control/data flow. They cannot prove that a loop retries on failure or that a timeout causes retries. The selected file list is not whole-repository coverage.

## Commands

```sh
REV=$(git -C /path/to/repo rev-parse HEAD)
cargo run --locked -p aiseeu-cli -- code scan --project pilot --revision "$REV" --repo /path/to/repo --file internal/gateway.go
cargo run --locked -p aiseeu-cli -- analyze retry-cost --project pilot --revision "$REV" --repo /path/to/repo --callsite generate --db .aiseeu/pilot.sqlite --catalog examples/pricing/synthetic.catalog --file internal/gateway.go
```

Repeat `--file` to select up to 16 committed .go files (maximum 256 KiB each; 100,000 visited syntax nodes per file; 1,024 markers per scan). Relative paths follow the existing narrow identifier grammar. The Git adapter checks commit type/full ID and tree entry regular blob mode, rejects symlinks and path traversal, caps subprocess stdout and disables remote protocols; use a trusted local Git installation and repository. The Go parser has a two-second parse budget. Source contents are transient; output contains paths, 1-based lines, explicit identifiers, selector label, blob/commit and rule ID, not snippets. No persistent code index or caching yet.

The runtime database must already be bound to the same project/full commit, with valid normalized attempt metadata and price catalog. The analysis uses read-only evidence, re-estimates prices on copies, checks explicit callsite + scope and returns a finding only if one supported marker links and observed attempts exist. Confirmed retries use explicit parent IDs, same operation/callsite and strict time ordering. Known estimates are partial; unknowns remain unknown. The printed candidate review and validation plan is deterministic, not a patch, verified optimization or guaranteed savings. Pricing catalog fixture rates are invented. The golden smoke verifies this path using a temporary Git repo and actual OTLP/SQLite transport, including dirty checkout isolation and wrong revision rejection.

Next: validate actual Archmazing source/telemetry contracts and expand supported wrappers deliberately; schema-versioned reports, MCP and before/after verification remain future work.
