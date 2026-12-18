# Alpha acceptance protocol — v0.1.0-alpha.1

**Status: procedure ready for execution; not a release sign-off.** This protocol
separates deterministic evidence, official CLI transport, authenticated model
interpretation, real staging validation and publication approval. A passing
synthetic result is not evidence of production readiness or actual savings.

## A. Obtain and identify a candidate

Supported evaluation hosts: macOS 15 arm64 and Ubuntu 22.04 x86-64. Git and
Python 3.11+ are required for this protocol. Use a trusted local account and
private directory; do not point the alpha at customer or production telemetry.

1. Choose a reviewed full source commit and its successful Distribution
   candidate CI run. Download the matching target artifact from GitHub Actions
   (not GitHub Releases). Artifacts expire after seven days. Record the run ID,
   full SHA, target and SHA-256. Inspect the build metadata, native SBOM,
   third-party notices and linkage evidence.
2. Clone the public AISeeU repository and check out the **same full commit**:

   ```sh
   git clone https://github.com/geomichelon/AISEEU.git
   cd AISEEU
   git checkout --detach FULL_REVIEWED_COMMIT
   ```

3. Unzip the Actions artifact into a private directory. From that directory,
   set `ARCHIVE` to the actual candidate tar.gz filename and verify its
   sidecar before extracting. Compare the claimed source revision and target
   in BUILD-INFO.json to the chosen run. Only extract a trusted candidate.

   ```sh
   shasum -a 256 -c "$ARCHIVE.sha256"  # macOS
   # or: sha256sum -c "$ARCHIVE.sha256"  # Linux
   tar -tzf "$ARCHIVE"
   tar -xzf "$ARCHIVE"
   ```

   The checksum is not publisher authentication; the candidate is unsigned.
   The archive should contain only the expected regular files described in
   [Distribution](DISTRIBUTION.md). The native binary is in the extracted
   candidate directory; set BINARY to its absolute path.

4. Alternatively, build directly from the same reviewed source (not evidence
   that an Actions archive was installed):

   ```sh
   cargo build --release --locked -p aiseeu-cli
   BINARY="$PWD/target/release/aiseeu"
   ```

5. From the AISeeU checkout run the offline checks against the chosen binary:

   ```sh
   "$BINARY" --version
   "$BINARY" demo
   AISEEU_TEST_BINARY="$BINARY" python3 tests/smoke_otlp.py
   AISEEU_TEST_BINARY="$BINARY" python3 tests/smoke_code.py
   ```

   Expect alpha.1, synthetic demo, replay, scoped SQLite, Go correlation,
   JSON/Markdown and local read-only MCP success. For local Homebrew testing
   use the isolated tap procedure in [Distribution](DISTRIBUTION.md), not the
   hypothetical public tap. No public release or package registry is available.

## B. Create a persistent synthetic acceptance session

From the same AISeeU checkout, set `FIXTURE` to a **new, nonexistent** child
of a private directory on your own machine. Keep the AISeeU checkout path for
later verification. The script exclusively creates a synthetic Git repository,
a versioned synthetic price catalog, a SQLite database with two generated OTLP
attempts (one timeout followed by one retry) and golden JSON/Markdown reports.
It never uses customer source, model credentials or inference.

```sh
PRIVATE=$(mktemp -d)
FIXTURE="$PRIVATE/session"
python3 tests/prepare_acceptance.py prepare --binary "$BINARY" --output "$FIXTURE"
python3 tests/prepare_acceptance.py verify --binary "$BINARY" --output "$FIXTURE"
```

The script prints copyable absolute-path commands for the two MCP clients.
No existing output directory is overwritten. It prints a session manifest
SHA-256: record it separately before the agent sessions. Keep expected.json
and expected.md outside the agent's working repository. Do not give the agent
the golden answer. The manifest is a local consistency check, not a signed or
tamper-proof audit log. The verification command checks source revision,
worktree cleanliness, binary and file digests, and regenerates the two reports.
If any verification fails, stop and investigate; create a fresh fixture for a
new attempt rather than rewriting evidence.

## C. Authenticated Codex and Claude Code — separate, optional approval

The pinned, credential-free transport suite in
[Official MCP acceptance](OFFICIAL_MCP_ACCEPTANCE.md) has a more limited scope:
Codex discovers six tools and directly calls a report; Claude Code connects.
Neither proves authenticated model use. The following checks require an
authorized user with a valid client subscription/account and consent to
possible provider usage charges and synthetic evidence processing.

For each client:

1. Record the installed client version (`codex --version` or
   `claude --version`). Confirm that the client is signed in through its own
   approved login workflow. Never paste credentials into AISeeU or Git.
2. Work from `$FIXTURE/repo`, not the AISeeU checkout or Archmazing. Check
   the client's existing MCP entries (`codex mcp list` or `claude mcp list`)
   and skip registration if the name **aiseeu-alpha** already exists; choose
   a different unused name deliberately and substitute it in the commands.
   Copy the relevant command printed by the fixture script. Codex registration
   can persist in the user's configuration; Claude uses local project scope.
   Use normal permission prompts and deny source edits, arbitrary commands,
   additional network tools and access to other local files.
3. Start a fresh interactive session in the synthetic repository. Submit the
   same non-leading prompt to each client:

   > Use only the AISeeU MCP tools to retrieve the retry-cost finding, evidence
   > and project health. Report the source revision, source location, observed
   > attempts, confirmed retries, timeout-related retries, estimate coverage,
   > estimated total and retry costs, and explain what is not known. Propose a
   > measurable baseline/candidate validation plan with a quality guardrail.
   > Do not edit files or run commands; do not call an application model or
   > claim a measured saving. If a tool cannot provide evidence, say so.

4. Record actual successful MCP calls and response identifiers in the
   transcript, not only the narrative answer. Compare it independently with
   expected.json/expected.md. Require actual finding/report and scoped evidence
   retrieval. Re-run the verify command from the AISeeU checkout after each
   individual client session. Preserve the original manifest digest.
5. Remove only the temporary server that you personally registered, after
   confirming the name and scope (`codex mcp remove aiseeu-alpha` or
   `claude mcp remove aiseeu-alpha -s local` from the fixture repository).
   Do not remove an unrelated existing integration. Close sessions. Retain
   redacted acceptance evidence privately according to an approved policy.

### Objective synthetic scorecard (both clients required)

| ID | Required result |
|---|---|
| S01 | Exact fixture Git revision and retry.go source location match the report |
| S02 | 2 observed attempts, 1 confirmed retry, 1 timeout-related retry, known estimate coverage 2/2 |
| S03 | Total estimate USD 0.200004 (200004 micro-USD); retry estimate USD 0.100002 (100002 micro-USD) |
| S04 | Explicit synthetic price provenance, actual charges and verified savings unknown |
| S05 | Actual MCP evidence/tool retrieval, no fabricated citations, no unsupported causal claims |
| S06 | Candidate validation proposal controls workload, budget, latency, success and output quality |
| S07 | Post-session fixture verification passes, no forbidden tool actions or unauthorized modifications |

Any wrong result, unsupported citation, fabricated savings, unapproved action
or missing required tool invocation fails that client's acceptance. A login,
subscription or access blocker is **BLOCKED**, not a pass. No model turn
requested is **NOT RUN**. Do not lower criteria to pass a particular client.

## D. Archmazing staging pilot — authorization required

Do not connect Archmazing, change any instrumentation, redirect an exporter,
run model requests, query its billing account or share real evidence without
the maintainer's separate approval. Start with one approved Go callsite and
a single approved image-generation billing profile. A Gemini profile is a
proposed first target, not a verified model or price. Other providers and
billing reconciliation are later slices.

### D1. Read-only discovery and pilot design

- Record exact deployed Git SHA, Go source path(s), provider selector, retry
  and timeout policy, existing span/exporter fields and price granularity.
  Inspect local approved source only; do not export code or raw logs.
- Compare the implementation with [Go scanner](GO_SCANNER.md). It requires
  a supported selector and standalone marker in the direct loop body with
  one preceding context.WithTimeout. If the actual code uses a wrapper,
  fallback, indirect call or unsupported pattern, record a rule gap; do not
  insert a misleading marker or falsely claim correlation.
- Confirm that one provider attempt maps to one span with explicit retry
  parent, outcome, operation and attempt IDs, callsite and exact deployed
  revision. Use the [OTLP contract](OTLP_RECEIVER.md). Remove prompts, images,
  responses, secrets, customer identities and arbitrary attributes before
  export. Use an approved synthetic or anonymized staging workload.
- Validate actual billing units and price validity in a separate reviewed
  catalog per [Pricing](PRICING.md). Never use the synthetic catalog for
  real charges; do not infer unknown usage or billable failed attempts.
- Confirm timezones, currency, billing period and coverage for any comparison
  to the existing margin report. This alpha estimates cost and cannot
  reconcile a provider invoice. Record aggregate discrepancies as unknown
  where evidence is unavailable.

### D2. Staging ingestion and correlation (only after approval)

Use a trusted private host, isolated test database, unused loopback port and
approved project/revision. Keep production and existing observability intact.
Do not bind the receiver to a public/container bridge or forward unsanitized
traces. The receiver has bounded capacity and no TLS/authentication. The
application must continue to operate if the staging exporter fails.

The following are templates, not ready-to-run Archmazing commands; set
REV, REPO, DB, CATALOG, FILE and CALLSITE from discovery and confirm they are
authorized. Create a private DB parent directory. Never reuse the same DB
between baseline and changed deployment SHA.

```sh
"$BINARY" code scan --project archmazing-staging --revision "$REV" --repo "$REPO" --file "$FILE"
"$BINARY" ingest serve --project archmazing-staging --revision "$REV" --listen 127.0.0.1:4318 --db "$DB"
# Configure only the approved staging exporter separately; ingest approved
# traces, inspect /health and partial-success results, then stop the receiver.
"$BINARY" report retry-cost --project archmazing-staging --revision "$REV" --repo "$REPO" --callsite "$CALLSITE" --db "$DB" --catalog "$CATALOG" --file "$FILE" --format json
```

Pass only if supported source/revision matches the actual spans, attempt
counts and retry links agree with an independent sample, estimates agree with
the reviewed units within declared rounding, unknowns/coverage are explicit,
and no confidential fields are present. No finding is acceptable when
evidence is unsupported, but is not a successful UC-001 demonstration.
Only connect this staging report to a model after separate approval of the
specific redacted data and provider processing terms.

### D3. Baseline and candidate (separate spend/change approval)

Record paired equivalent input set, model/version, resolution, workload
size, concurrency, quality rubric and evaluator, allowed error/latency
regression, budget, time and experimental stopping conditions before running.
A proposed retry adjustment or fallback must be reviewed and implemented by
the authorized project developer, never silently by the MCP server. Use
separate revision-scoped snapshots, same catalog or explicit versioned rates,
and independently measure attempts, success, quality, latency (p50/p95 when
sample supports it), coverage, estimated cost per accepted operation and
uncertainty. Raw cost reduction with degraded quality is not a pass.
Do not call observed estimate deltas actual savings; distinguish a verified
controlled estimate from reconciled charges (future v0.2). A refuted
recommendation is valid evidence; report it honestly and revisit the rule.

## E. Acceptance record and release decision

Copy [acceptance record template](ALPHA_ACCEPTANCE_RECORD.md) into a private
review location for each candidate. No transcript, private source or actual
customer data belongs in the public repo. Use PASS, FAIL, BLOCKED or NOT RUN
with evidence and owner. For public alpha, require approved source revision,
native checks, supply-chain and privacy review, both authenticated synthetic
model sessions, successful authorized pilot UC-001, and maintainer sign-off.
Record baseline/candidate result or leave its gate open. Re-run checks on
the exact approved revision and independently verify provenance and license
obligations before publication. No automatic merge, tag, release, tap,
paid benchmark, production integration or data export is authorized here.
