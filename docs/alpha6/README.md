# AISeeU alpha.6 — parallel implementation handoff

Status: planned work; no feature implementation or release claim. Published alpha.5 is the immutable baseline for this effort (main merge 1dbae8c270597ab067c9d39fba9010bc9650448a, source 61efa196ec17b9fdbefe5b801c95189ad0fc27b6). Linux binary distribution is deferred to issue #34; Linux source builds remain in functional testing.

| ID | Branch | Prompt | Acceptance |
|---|---|---|---|
| A6-01 | feat/connector-lifecycle | [Prompt](prompts/A6-01.md) | [Feature](features/A6-01.feature) |
| A6-02 | feat/incremental-discovery | [Prompt](prompts/A6-02.md) | [Feature](features/A6-02.feature) |
| A6-03 | feat/ai-quality-gates | [Prompt](prompts/A6-03.md) | [Feature](features/A6-03.feature) |

## Orchestration
Each agent owns one branch and at most one local worktree. Maximum three active worktrees for AISeeU (count existing worktrees first; if the budget is exhausted, wait, do not delete/reassign a worktree). Run `git worktree list`, `git status`, `git fetch origin`, verify the branch ref and its lineage. Use separate build output directories (`CARGO_TARGET_DIR`) when practical. Never force-push, clear user changes, or start another agent's branch. The three feature branches start from the same main revision; handoff docs live on a separate remote documentation branch, not a fourth local worktree. Read the prompts using `git show origin/docs/alpha6-agent-handoff:docs/alpha6/prompts/A6-01.md` (substitute ID); no checkout required.

Agents should design standalone modules, tests, and dedicated docs first. Do not concurrently edit workspace manifests/lockfiles, central CLI dispatch, dashboard shell/API router, MCP dispatch, shared role policy, README, ROADMAP or workflow files. If wiring is necessary, propose a focused patch/handoff; an integrator resolves these shared seams serially before final acceptance. Do not bypass tests or authorization while waiting for wiring. Each agent may run local tests in its worktree and open a draft PR with commit SHA, commands, test output summary, coverage limits, exact shared integration requests and unresolved issues. Gherkin scenarios are acceptance specifications; implement executable Rust/integration regressions for them, not merely text files.

## Common gates
- Rust 1.89 locked build; keep alpha.5 version and published formula/Cask unchanged until consolidated release approval.
- Run targeted tests, `cargo fmt --all -- --check`, `cargo test --locked --workspace`, relevant existing offline smoke tests and `cargo clippy --locked --workspace --all-targets -- -D warnings` where supported; report genuine failures, never claim success without execution. Validate Ubuntu x86-64 and macOS ARM64 functional behavior via CI; distribution evidence/attestation is separate.
- Privacy: committed source only where applicable; approved local scope; synthetic fixtures; no provider calls, real secrets, private data, automatic source modifications, or remote listeners. Maintain local team permissions and read-only MCP contract.
- Review each PR, then integrate serially on a designated existing worktree. Re-run combined tests/security review, update architecture/README/roadmap and only then consider version bump and experimental release. No agent merges or publishes independently.
