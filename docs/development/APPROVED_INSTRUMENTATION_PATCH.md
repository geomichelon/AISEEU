# Owner-approved instrumentation patch (experimental)

AISeeU produces a committed-source review plan; an existing coding agent (Claude Code/Codex) may propose a minimal unified Git patch for the selected sites. The new optional Python helper validates the patch against the exact plan revision and blob, requires a clean tracked worktree and index, permits only ordinary text edits to selected regular source files, and applies only after explicit owner approval of the exact patch SHA-256. It is not an automatic instrumenter, semantic verifier, or model runner.

1. On a disposable development branch of the customer project, run `aiseeu instrument --preview --format json > /private/path/plan.json`.
2. Ask the existing agent to propose a unified Git diff for the reviewed sites, without writing the project or changing retry, timeout, cancellation or exporter behavior. Save and inspect it outside the repository as `/private/path/change.patch`.
3. Run the verifier with the project path, review output and the complete diff:
   ```sh
   python3 scripts/review_instrumentation_patch.py --repo /path/to/project --plan /private/path/plan.json --patch /private/path/change.patch
   ```
4. Only the maintainer can explicitly authorize the exact bytes:
   ```sh
   python3 scripts/review_instrumentation_patch.py --repo /path/to/project --plan /private/path/plan.json --patch /private/path/change.patch --apply --approve-sha256 REVIEWED_DIGEST
   ```

Run the helper from the AISeeU checkout, using Python 3.10+ and trusted Git. It does not install dependencies, stage, commit, run application code or automatically verify semantics. Never approve a patch solely because the helper accepts it. Use an exclusive trusted worktree; races with other processes are not fully prevented. To discard the change on that disposable branch, review the diff and use Git restore on only the explicitly modified files (this discards modifications to those files). Do not restore unrelated changes. Test success, failure, retries, cancellations, exporter failure and telemetry redaction with fake providers before accepting the change; then commit deliberately and configure a new revision-pinned workspace.
