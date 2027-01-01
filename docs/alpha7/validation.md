# A7-01 development validation

The baseline is `feat/alpha6-integration` at
`ae5e66f051a3c26aae0bd1ddd57dcc96ba91830c`, combining #36, #37 and #38.
The combined baseline passed independent review and
[run 53060887238](https://github.com/geomichelon/AISEEU/actions/runs/53060887238)
with 142 Rust tests on each target. This is the approved base of the stacked
draft. No merge into `main` or distribution change is part of this increment.

## Local results

The code commits are `733ddee0` and `50d2d067`. The final regression additions
were tested at `05ec8874e144f98f2925bfb37d5c50838919a26f`. The results below
are for macOS ARM64, Rust 1.89.0, Python 3.13.4 and Node 16.16.0. The
[CI matrix](../../.github/workflows/ci.yml) also targets Ubuntu x86-64. The PR
checks for its exact SHA are the source for hosted results. The baseline run
above covers alpha.6 only.

| Validation | Local outcome |
| --- | --- |
| Rust format, workspace all-target check, strict Clippy, offline demo | All passed |
| Locked workspace tests including doctests | 154 passed, 0 failed, 0 ignored |
| Offline publication-script contracts | Shell syntax passed and 4 Python tests passed |
| JavaScript interaction contracts | All 3 passed using the actual handlers and mocked DOM and API |
| Offline smoke scripts | All 21 passed, including real local dashboard HTTP and MCP stdio |
| [Tutorial](tutorial.md) shell blocks | Passed in a fresh temporary repository with 5 rows, including 2 ambiguous targets and 1 reviewed private identity |

An initial workspace run exposed a collision between temporary repository names
in parallel tests. A process-local counter now makes the fixtures distinct.
The complete local suite passed after the correction. Review also led to the
incomplete-gateway guard, rejection of isolated carriage returns, a separate
collection for configured references and validated source windows that omit
unrelated cost totals. The latest regression tests exercise unused private
entries and selecting the configuration view via the dashboard change event.

## Reproduction commands

Use a dedicated absolute target directory. Cargo ran with cached dependencies.
The smoke scripts used a clean environment with PATH, HOME, these Cargo
settings, the test binary path, bytecode disabled and keychain access disabled.
Loopback access is needed for the local receiver and dashboard tests.

```sh
set -eu
export CARGO_TARGET_DIR="$(mktemp -d)"
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PYTHONDONTWRITEBYTECODE=1 AISEEU_KEYCHAIN=0
export AISEEU_TEST_BINARY="$CARGO_TARGET_DIR/debug/aiseeu"
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p aiseeu-cli -- demo
node tests/dashboard_interaction.cjs
node tests/dashboard_live_interaction.cjs
node tests/dashboard_live_lifecycle.cjs
bash -n scripts/notarize_macos.sh
python3 -B tests/test_notarization_evidence.py
python3 -B tests/test_release_notice_retry.py
for name in otlp code dashboard_live team onboarding model_intelligence \
  extended_model_discovery source_cost external_import billing openai_billing \
  anthropic_billing replicate aws_billing azure_billing promptfoo quality_gates \
  phoenix cloud_metrics approved_patch connector_lifecycle
do
  env -i HOME="$HOME" PATH="$PATH" CARGO_TARGET_DIR="$CARGO_TARGET_DIR" \
    CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true AISEEU_KEYCHAIN=0 \
    AISEEU_TEST_BINARY="$AISEEU_TEST_BINARY" PYTHONDONTWRITEBYTECODE=1 \
    python3 -B "tests/smoke_$name.py"
done
```

## Acceptance evidence

The [Rust CLI tests](../../crates/aiseeu-cli/tests/extended_model_discovery.rs)
and [offline multi-language smoke](../../tests/smoke_extended_model_discovery.py)
exercise the [ten scenarios](features/A7-01.feature). The latter creates an
isolated Git project with synthetic Go, Python and JavaScript source, explicit
modalities, a gateway and a scoped private map. No production source is needed.

| Scenario | Positive and negative checks |
| --- | --- |
| 1. Committed configuration | `committed_declarations_retain_identity_modality_and_blob_only` checks revision, blob, entry, file, kind and exact identity while ignoring dirty and untracked replacements. |
| 2. Static alias | The same test checks the `chat` candidate. The smoke verifies that shared code and configuration yield no observed calls. |
| 3. Ambiguity | `aliases_with_multiple_targets_dynamic_bindings_weights_or_fallbacks_never_choose_a_target` plus cross-file, incomplete and dynamic gateway cases withhold the identity. |
| 4. Custom identity | `reviewed_private_ids_are_redacted_scoped_and_never_cached` and the smoke check missing, stale, changed, public, linked and duplicate maps, plus suppression of raw IDs, both digests and the unused index. |
| 5. Modality | The declaration test and smoke assert all five declared modalities and unknown without metadata. |
| 6. Sensitive input | `unsupported_controls_secrets_and_malformed_or_excessive_documents_fail_closed`, YAML control tests and a synthetic credential field in a second gateway test redaction and incomplete coverage. |
| 7. Bounds | Duplicate-key and nesting tests, malformed and oversize fixtures and `bounded_projection_marks_truncation_explicitly` cover rejection and partial results. |
| 8. Invalidation | `full_and_checkpoint_scans_agree_after_config_policy_rename_and_deletion` and `checkpoint_recomputes_aliases_across_unsupported_modified_and_deleted_gateway_files` compare scans after changes. The map test also compares changed assertions. |
| 9. Evidence isolation | `configured_identity_is_distinct_from_listing_and_observation` checks listed but unobserved configuration. Existing exact joins and `source_windows_exclude_unrelated_costs_and_arbitrary_text` cover source isolation. |
| 10. Read-only access | `prepared_configuration_has_scoped_read_only_bounds_and_closed_vocabulary`, the [dashboard handler](../../tests/dashboard_live_interaction.cjs) and smoke check CLI/MCP/dashboard parity, pagination, viewer denial, unexpected arguments, tampered snapshots, unchanged files and no connector activation. |

## Security and outstanding gates

The [contract](../development/EXTENDED_MODEL_DISCOVERY.md) details parser,
file and output budgets. The candidate uses existing dependencies, a restricted
YAML grammar and no external resolver. Owner review is a local assertion. A
private machine and trusted Git repository are assumptions. Only committed
inputs at fixed paths qualify for configuration discovery. The opt-in map stays
in the local workspace. Real agent clients, browser rendering, live APIs,
inference, private repositories and release acceptance were outside these tests.
The [pilot plan](tutorial.md#optional-archmazing-pilot-requires-separate-approval)
requires separate authorization.
