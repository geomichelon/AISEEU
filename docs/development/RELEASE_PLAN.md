# Release plan — approval gated

AISeeU Community is Apache-2.0. Development remains on a reviewable branch/PR; do not merge, tag or publish without maintainer review. This is a proposed release path, not an announcement.

1. Review alpha quality, privacy and supply-chain dependency licenses/advisories using the [security review and repeatable gates](SECURITY_REVIEW.md); generate release candidate from locked source. See [candidate packaging](DISTRIBUTION.md) for the CI-only archives and isolated Homebrew test. Validate actual Codex and Claude Code sessions with approved synthetic data, then approved Archmazing staging evidence.
2. GitHub pre-release: tag an approved reviewed commit with SemVer pre-release version, attach verified CLI binaries for initially tested targets (start with Linux x86-64, expand to macOS arm64 and other targets only after target-specific build/install/smoke). Include license, notices as applicable, SHA-256 checksums, changelog, known limitations, configuration and migration notes. Keep binary signing/provenance and CI release permissions reviewed; no publishing workflow enabled by default.
3. Installation: initially GitHub release download or source build with pinned Rust and Git. Use a dedicated Homebrew tap and/or Cargo distribution only after names, platform targets and crate publishing configuration are verified; workspace crates currently set publish=false. No automatic package installation or paid services.
4. Public launch: after real pilot results and maintainer approval, write reproducible case study (approved/redacted), support matrix, security/reporting policy and public contribution workflow. Publish launch messaging only with authorization. Do not label an alpha production-ready.
5. Pro and Okovia Cloud remain later commercial tracks; no mandatory provider subscription, SaaS backend or activation for Community.

CI-only unsigned development artifacts may be generated for review; no tag, GitHub Release attachment, package registry listing, public tap publication, merge or public announcement is authorized by this plan.
