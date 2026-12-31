# AISeeU — next model discovery increment (proposed alpha.7)
Status: planned, not implemented or released. Alpha.5 source formula remains published; alpha.6 PRs #36, #37 and #38 require integration and independent review. This handoff expands the existing model intelligence roadmap, not a new runtime gateway.

## A7-01 — Extended Model Discovery
Discover more model declarations in committed structured configuration and explicitly reviewed gateway mappings, including text, image, video, audio and embedding use cases. Keep configured, detected, observed and catalog-listed evidence separate. No claims of effective routing, live availability, deployment, execution, entitlement, modality or cost attribution based on a declaration alone.

- [Agent prompt](prompts/A7-01.md)
- [Acceptance scenarios](features/A7-01.feature)

## Sequence and worktree policy
1. Finish alpha.6 integration from PRs #36–38 with one designated integrator, resolving shared CLI/discovery/RBAC/CI/README/roadmap edits; respect current project worktree ownership. Review combined CI and no-regression tests on macOS ARM64 and Ubuntu x86-64. Retain the published formula and Cask until explicit release approval.
2. Once one of the maximum three local AISeeU worktrees becomes free and the consolidated alpha.6 baseline has been accepted, branch `feat/extended-model-discovery` from that baseline, record its exact SHA, and execute A7-01. No fourth worktree, forced checkout, reset, or deletion of someone else's work. No new branch is needed merely to read this handoff.
3. Open a draft PR with exact head, executable tests, coverage and limitations; request independent security/functional review and cross-platform CI. Do not publish or bump version as part of this task.

Read-only pilot for Archmazing: use synthetic fixtures and then, with the owner's separate authorization, run discovery on its actual trusted committed repository. Do not modify Archmazing, call live APIs, read .env/secrets or publish private model IDs.
