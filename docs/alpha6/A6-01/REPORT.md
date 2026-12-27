# A6-01 implementation candidate

Base alpha.5 main1dbae8c270597ab067c9d39fba9010bc9650448a; task branch
feat/connector-lifecycle. Handoff sourcef6e31fbaf3c245badcc966f54b359863d4e4e605.
Original untracked tests/features/connector_lifecycle.feature remains untouched
and is not staged as agent-owned work. No version/release/Homebrew change.

Implementation: connector_lifecycle domain/sidecar+audit+kernel lock; native and
Builder adapters, CLI and existing dashboard/team auth/UI wiring. No MCP mutation
or parallel wallet/server/credential store. [Contract/limits](../../development/CONNECTOR_LIFECYCLE.md).
Root supplied shared wiring/main/roles/UI/CI and README/ROADMAP; executor owns
module/adapters/tests/docs. Root also corrected one pre-existing collapsible_if form in macOS credentials.rs
(on each of the three task branches) for the pinned Clippy gate, with unchanged conditions.

## Scenario traceability

| A6-01 scenario | Executable proof |
|---|---|
| Disable without losing history | unit disable_survives_restart_and_retains_history_and_secret_free_audit; CLI disabled_all_cli_sync_paths_refuse_before_missing_credentials; HTTP smoke restart/audit |
| Re-enable with explicit validation | unit enable_validates_without_starting_work; CLI disabled_all_cli_sync_paths; HTTP no output/sync on enable |
| Unauthorized mutation | unit unauthorized_all_mutations_leave_state_unchanged; HTTP real viewer/developer403 for all3actions, including forged replacement |
| Invalid reconfiguration is atomic | unit invalid_configuration_preserves_state_and_audits_failure_without_payload + write_failure_and_dry_run_leave_state_intact; CLI native_scope_change_and_invalid_secret_config_are_rejected_atomically |
| Scope changes do not relabel history | CLI custom_scope_reconfiguration_keeps_public_history_and_report_readable compares public history and ordinary report old-model/configrevision1; native incompatible changes explicitly rejected |
| Disable and sync cannot race | unit in_flight_sync_is_serialized_and_disable_audited; CLI disable_serializes_with_another_process_sync_lock_and_audits_after_release |

The original three scenarios are subsets of the first three rows. Gherkin is a
specification, not execution. Offline Builder sample import is tested; no provider
semantics or live connectivity are claimed. Existing native/Builder/team/MCP
regressions and final gates are recorded below only after execution.

## Attempts and limitations

Initial normal Cargo resolution failed sandbox DNS; offline confirmed uncached
tree-sitter-java. Authorized network-enabled Cargo downloaded locked public crates.
Initial compile attempts failed borrow/type-coercion checks; fixed before execution.
An early unit run was5PASS/2FAIL from fixture timestamp collisions on parallel
macOS tests; unique AtomicU64 suffix fixed the harness. Subsequent units7PASS and
CLI6PASS (before final full-suite verification). These are not a successful red
business-test cycle; no missing symbol/compile failure is represented as such.

HTTP first attempt could not bind in sandbox; authorized loopback execution then
caught an invalid fixture OpenAI project ID. Corrected to proj_fixture. Corrected
preflight fixture to include approved:true so a400 proves disabled guard rather
than request-shape rejection. HTTP environment uses an allowlist and disables
Keychain; no inherited provider credentials. No sensitive session values logged.

## Final local gates

- `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/private/tmp/aiseeu-alpha6-target-a601 CARGO_BUILD_JOBS=2 cargo test --offline --locked --workspace`: PASS,114tests across19result groups (includes8lifecycle unit and6dedicated CLI integration tests). See workspace-final.log; prior113-test run retained separately.
- Same environment, `cargo clippy --offline --locked --workspace --all-targets -- -D warnings`: PASS; clippy.log.
- `cargo fmt --all -- --check`, `git diff --check`: PASS.
- `node tests/dashboard_live_interaction.cjs`: PASS existing UI regression.
- `node tests/dashboard_live_lifecycle.cjs`: PASS owner/admin enable-disable-reconfigure controls and developer/viewer no mutation; deterministic DOM fixture, not browser rendering.
- `AISEEU_TEST_BINARY=/private/tmp/aiseeu-alpha6-target-a601/debug/aiseeu python3 tests/smoke_connector_lifecycle.py`: PASS real loopback HTTP, team auth/roles/approval/restart, enabled custom preflight reports missing credential rather than nested-lock busy; disabled native/custom preflight precedes credential access.
- Same binary, `python3 tests/smoke_team.py`: PASS role updates/expiry/revocation/project/audit persistence regression.
- Same binary, `python3 tests/smoke_dashboard_live.py`: PASS existing live-dashboard regression.

HTTP loopback smokes required sandbox escalation for local bind. Dedicated lifecycle fixture uses env allowlist +AISEEU_KEYCHAIN=0; CLI fixture env is cleared. No live provider/Keychain credential or external provider operation was used. Test process holding the lock has an explicit5s child completion deadline; mutation itself serializes with existing sync, not a cancellation or arbitrary timeout policy.

Root's workflow adds Ubuntu22x86-64/macOS15ARM64 functional matrix, Rust1.89 host assertion and Python3.12 setup (existing notarization test uses hashlib.file_digest absent in Ubuntu22 default Python3.10). Local macOS validation does not claim Ubuntu CI/distribution approval. New lifecycle HTTP/UI gates are included. Official Claude/Codex client smoke, live provider validation and clean-user OS acceptance NOT RUN; MCP workspace/connector regressions ran without mutation tools being added. No independent security certification, release or merge claimed.


Final text-only correction: Builder history note now names the saved configuration
manifest rather than only installed manifest. Dedicated CLI suite rerun6/6PASS in
cli-final.log; runtime logic unchanged. Local toolchain rustc/cargo1.89.0,
aarch64-apple-darwin. Final workspace114 includes the original native/Builder and
MCP unit/integration regressions. No local test establishes Ubuntu execution;
that functional gate is delegated to the draft PR CI matrix.

The generated tests/__pycache__ directory was absent at initial preflight and
contained only bytecode from this executor's smoke imports; removed after tests.
Future Python test execution should use PYTHONDONTWRITEBYTECODE=1. User Gherkin
SHA256 remains09f39dc95fd333de3ecee2531631b376b9c58c5017faaa61547057205c46f9e2.

Evidence normalization: removed trailing whitespace and blank final lines from
Cargo stdout/stderr logs without changing errors, statuses, test names or results.
The first staged check reported those log-only whitespace issues; corrected in
follow-up before publication. CLI help/discovery text was extended after runtime
gates; a focal build/help check follows, with no lifecycle behavior change.
