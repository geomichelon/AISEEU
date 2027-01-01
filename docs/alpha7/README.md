# AISeeU — next model discovery increment (proposed alpha.7)

A7-01 is a development candidate. PRs #36, #37 and #38 were combined and
reviewed on `feat/alpha6-integration`. The accepted base for
`feat/extended-model-discovery` is
`ae5e66f051a3c26aae0bd1ddd57dcc96ba91830c`. The stacked draft leaves
`main`, the published alpha.5 source formula and the binary Cask unchanged.

## A7-01 — Extended Model Discovery
Discover more model declarations in committed structured configuration and explicitly reviewed gateway mappings, including text, image, video, audio and embedding use cases. Keep configured, detected, observed and catalog-listed evidence separate. No claims of effective routing, live availability, deployment, execution, entitlement, modality or cost attribution based on a declaration alone.

- [Agent prompt](prompts/A7-01.md)
- [Acceptance scenarios](features/A7-01.feature)
- [Contract and security boundaries](../development/EXTENDED_MODEL_DISCOVERY.md)
- [Offline tutorial and optional pilot](tutorial.md)
- [Execution record and scenario coverage](validation.md)

## Sequence and worktree policy
1. Finish alpha.6 integration from PRs #36–38 with one designated integrator, resolving shared CLI/discovery/RBAC/CI/README/roadmap edits; respect current project worktree ownership. Review combined CI and no-regression tests on macOS ARM64 and Ubuntu x86-64. Retain the published formula and Cask until explicit release approval.
2. Once one of the maximum three local AISeeU worktrees becomes free and the consolidated alpha.6 baseline has been accepted, branch `feat/extended-model-discovery` from that baseline, record its exact SHA, and execute A7-01. No fourth worktree, forced checkout, reset, or deletion of someone else's work. No new branch is needed merely to read this handoff.
3. Open a draft PR with exact head, executable tests, coverage and limitations; request independent security/functional review and cross-platform CI. Do not publish or bump version as part of this task.

Read-only pilot for Archmazing: use synthetic fixtures and then, with the owner's separate authorization, run discovery on its actual trusted committed repository. Do not modify Archmazing, call live APIs, read .env/secrets or publish private model IDs.
