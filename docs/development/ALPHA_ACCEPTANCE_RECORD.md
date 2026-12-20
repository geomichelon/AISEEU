# Alpha acceptance record — blank template

Keep completed records in a private, access-controlled location. This blank
template contains no real data and establishes no approval. Use PASS, FAIL,
BLOCKED, NOT RUN. Mark a gate PASS only with a reproducible result.

## Candidate identity
- Review date / reviewer:
- AISeeU full commit / version:
- Platform, OS, CPU, binary SHA-256 / Actions run / artifact ID:
- Lockfile hash / SBOM and notice review reference / linkage review:
- Fixture manifest SHA-256, stored outside fixture:
- Codex version / Claude Code version:

## Gate results

| Gate | Status | Evidence or reason | Reviewer |
| --- | --- | --- | --- |
| A: CI, archive, offline install and local smoke | NOT RUN | | |
| B: fixture creation and deterministic replay | NOT RUN | | |
| C: Codex authenticated S01–S07 | NOT RUN | | |
| C: Claude Code authenticated S01–S07 | NOT RUN | | |
| D1: scoped staging design approval and source mapping | NOT RUN | | |
| D2: staging UC-001 with independently checked evidence | NOT RUN | | |
| D3: baseline/candidate experiment reviewed and verified | NOT RUN | | |
| Security/privacy and license obligations review | NOT RUN | | |
| Archive provenance and signing verification | NOT RUN | | |
| Maintainer publication decision | NOT RUN | | |

## Client evidence (one section per client)
- Session date and version; redacted transcript reference:
- S01 source revision/location:
- S02 attempt/retry/coverage counts:
- S03 estimated total/retry micro-USD:
- S04 synthetic provenance, charges/savings unknown:
- S05 actual MCP tool calls and evidence IDs:
- S06 validation plan and quality safeguard:
- S07 post-session verification evidence, permissions and cleanup:
- Failures, limitations, retest owner:

## Staging pilot (do not fill until approved)
- Scope / environment / data approval / approved reviewer:
- Deployed revision and selected callsite; rule suitability:
- Span mapping / coverage / missing fields / independent comparison:
- Price catalog/version/units/validity / aggregate variance and limitations:
- Exporter isolation and privacy controls:
- Experiment budget, stop conditions and prespecified quality acceptance:
- Baseline and candidate revisions, workloads and result references:
- Observed cost/quality/latency deltas; confidence; known/unknown actual charges:
- Decision / remaining blockers / follow-up owner:

## Approval
- Security and license review:
- Approval of both client sessions and pilot:
- Exact release commit and artifact digests:
- Maintainer publication authorization (separate, explicit):
- Publication and rollback owner:
