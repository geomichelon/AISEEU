# A6-02 implementation evidence

Baseline: `1dbae8c270597ab067c9d39fba9010bc9650448a`. Requirements: handoff `f6e31fbaf3c245badcc966f54b359863d4e4e605`, `docs/alpha6/prompts/A6-02.md` and `features/A6-02.feature` (six scenarios; no Examples). The user's original untracked `tests/features/incremental_discovery.feature` is preserved and is not part of this delivery.

Implementation: existing discovery loops now accept a private derived-evidence checkpoint. Normal discovery and legacy `--since` stay available. Root supplied the focused CLI dispatch/help wiring and the functional CI Ubuntu/macOS ARM matrix; release/distribution/version files are unchanged. See [contract](../../development/INCREMENTAL_DISCOVERY_CHECKPOINTS.md).

| Acceptance | Executable coverage |
|---|---|
| Reuse unchanged evidence; full bounded equivalence | `reuse_changed_deleted_manifest_and_alias_agree_with_full`, `changed_alias_and_deleted_model_are_current_and_go_is_reused` |
| Remove stale references | same tests: delete/rename source and replace model/alias IDs; `three_changed_sources_preserve_unchanged_evidence` covers the original three-file case and unchanged workspace config/DB |
| Committed dependency; suggestion only | manifest add/remove in `reuse_changed_deleted_manifest_and_alias_agree_with_full`; existing `connector_builder` delta regression; implementation makes no connector-state calls |
| Invalid checkpoint recovery | `corrupt_checkpoint_falls_back_without_dirty_or_untracked_evidence`, `incompatible_and_nonancestor_checkpoints_fall_back`, `nonancestor_history_is_not_reused`, `oversized_checkpoint_falls_back_and_unknown_input_is_rejected`, `unavailable_current_blob_does_not_reuse_stale_evidence` |
| Privacy/partial coverage | bounded-tree test, corrupt/dirty/untracked test, linked-source/checkpoint test, forged-cache test |
| Failed write preserves prior | read-only workspace, linked checkpoint, competing/stale lock tests; unit `replacement_and_scope_change_failures_preserve_previous_bytes` injects rename failure and changes config/HEAD before writing |

Execution record (local macOS ARM64, pinned Rust 1.89): First attempt `/private/tmp/a602-red.log` failed dependency resolution (crates.io DNS), before compiling/running any functional assertion: not a functional red. `/private/tmp/a602-green.log`: 9/9 focused tests passed. `/private/tmp/a602-green2.log`: 11 passed, 2 fixture setup failures caused by colliding time-based temporary directory names; fixed with an atomic per-process counter. `/private/tmp/a602-green3.log`: 13/13 passed. `/private/tmp/a602-workspace.log` and `/private/tmp/a602-workspace-final.log`: workspace passed before final review coverage was added. The accepted final run is `/private/tmp/a602-workspace-final2.log`: **116 passed, 0 failed, 0 ignored across 19 suites**, including all 15 checkpoint integration tests, the new checkpoint unit test, existing connector-builder/legacy delta tests, model scanner tests and Go adapters.

Final commands (all Cargo gates used `CARGO_TARGET_DIR=/private/tmp/aiseeu-alpha6-target-a602 CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`):

| Command | Result | Local log |
|---|---|---|
| `cargo test --locked --workspace` | PASS, 116/0/0 | `/private/tmp/a602-workspace-final2.log` |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | PASS | `/private/tmp/a602-clippy-final.log` |
| `cargo fmt --all -- --check` | PASS | `/private/tmp/a602-fmt-final.log` |
| `git diff --check` | PASS | empty output |
| `AISEEU_TEST_BINARY=/private/tmp/aiseeu-alpha6-target-a602/debug/aiseeu python3 tests/smoke_onboarding.py` | PASS on loopback-permitted rerun | `/private/tmp/a602-smoke-onboarding-rerun.log` |
| `AISEEU_TEST_BINARY=/private/tmp/aiseeu-alpha6-target-a602/debug/aiseeu python3 tests/smoke_model_intelligence.py` | PASS, offline | `/private/tmp/a602-smoke-models.log` |

The first Clippy run found four collapsible conditionals in the new module plus an existing macOS-only `credentials.rs` conditional. The owner fixed the new ones; root supplied the mechanical baseline credentials fix consistently across branches. The final strict run passed, with no lint allowances. The first onboarding smoke failed ephemeral receiver readiness under the sandbox; its explicitly permitted localhost-only rerun passed the existing OTLP ingestion/replay, onboarding, report/MCP, revision, instrumentation, multilingual privacy and offline examples checks. No provider was used. Logs of failed attempts are retained separately and are not counted as passed tests.

Root contributions included CLI/help wiring, README/roadmap links, the shared mechanical macOS lint fix, and the functional CI matrix (Ubuntu 22.04 x86-64 and macOS 15 ARM64). CI results on the eventual pushed SHA are pending; local macOS results do not claim Ubuntu execution.

The first own target (821 MiB, debug enabled) was removed only after its process exited and logs were retained; it was rebuilt at `/private/tmp/aiseeu-alpha6-target-a602` using debug=0, incremental=0, jobs=2. No other agent's artifacts, user files or credentials were touched.

Not claimed: real project/staging accuracy, complete semantic dependency/model resolution, runtime attribution, provider authorization, crash/power-loss directory durability, hostile OS filesystem isolation, release readiness or distribution acceptance. Cross-platform functional CI remains pending execution on the pushed SHA.

## CI infrastructure correction after first push

The Ubuntu 22.04 PR36 job `161323437253` on `f2c73c96649d3defc4f83805bcf5002e5cd1faab` failed in the existing offline `tests/test_notarization_evidence.py` before Rust feature acceptance: its Python 3.10 runtime lacks `hashlib.file_digest` (`AttributeError`). The retained job log is `/private/tmp/a602-ubuntu-job.log`. This is an acceptance-runner prerequisite failure, not a discovery test failure or a notarization/distribution result.

Root added checksum-pinned `actions/setup-python@a26af69be951a213d495a4c3e4e4022e16d87065` selecting Python 3.12 before the offline scripts, consistently across the three feature branches. No Rust, test, notarization, distribution or Homebrew source changed in this correction. The 116-test local Rust evidence applies to the unchanged Rust tree; Rust gates were not rerun for this workflow/document-only commit. Root reported Actionlint PASS for all three workflow copies. The replacement CI run on the new pushed SHA remains pending and must be checked independently.
