# Native evidence and artifact provenance

For every development candidate the distribution workflow uses the pinned
cargo-cyclonedx 0.5.10 binary (platform-specific SHA-256 checked before use)
and the locked Cargo graph. The archive includes:

- SBOM.cdx.json: CycloneDX 1.5 for the CLI binary project and target.
- THIRD-PARTY-NOTICES.txt: collected notices, with source labels and hashes.
- NOTICE-REVIEW.json: package identities, locked registry checksums, notice
  locations and digests, source revision, target, binary and lockfile hashes.
- NATIVE-LINKAGE.txt: file type, native dynamic linkage and Rust compiler info.

The notice collection follows normal and build dependencies from the CLI root
in target-filtered Cargo metadata and omits dev-only edges. If published crate
notices are missing, the three allowlisted upstream projects are queried at
the exact Git SHA declared in the registry crate; missing required files
fail the job. The previous six follow-ups are printed in CI and recorded in
the manifest. No remote notice content is executed. SQLite's embedded opening
source notice is collected separately. This is not proof of the complete
linked binary contents, formal SBOM schema conformance, legal compliance, or
reproducible compilation. Host build dependencies, standard library, compiler,
native system libraries and all applicable obligations still need independent
review. Review results from the exact release revision.

## Signing path (not yet executed)

PR builds remain unsigned and have contents:read only. After source and
release approval, an authorized maintainer can manually run Distribution
candidate CI on main with attest=true. A separate job downloads only artifacts
from that run and checks their checksums, then uses pinned actions/attest
with GitHub OIDC to attest archive build provenance and binary SBOM.
Only that job has id-token:write and attestations:write. This does not create
a release, tag, tap or registry entry. Attestations are associated with the
repository and may be publicly discoverable. Do not trigger until approved.

Verify the exact archive after download (GitHub CLI with applicable access):

```sh
gh attestation verify ARCHIVE.tar.gz --repo geomichelon/AISEEU \
  --signer-workflow geomichelon/AISEEU/.github/workflows/distribution.yml
gh attestation verify ./aiseeu --repo geomichelon/AISEEU \
  --predicate-type https://cyclonedx.org/bom \
  --signer-workflow geomichelon/AISEEU/.github/workflows/distribution.yml
```

SHA-256 sidecars alone are not authenticity proofs. GitHub attestations do
not replace Apple Developer ID signing/notarization, which remains a separate
release decision. No signing credentials or paid model APIs are required for
ordinary PR candidate builds.
