# Distribution candidate — no publishing

The pull-request [Distribution candidate CI](../../.github/workflows/distribution.yml)
workflow builds native optimized binaries from locked dependencies on Ubuntu
22.04 x86-64 and macOS 15 arm64. The candidate archive contains the binary,
project license, candidate notes, build metadata (revision, target, Rust/Cargo versions, binary and lockfile hashes), CycloneDX 1.5 SBOM, third-party notices, notice review manifest and native linkage evidence. SHA-256 sidecars are verified before
extraction; tar members are restricted to the expected regular files. Archive
headers are normalized, but the executable is not claimed reproducible or signed.

Each job verifies the extracted binary with the offline demo and existing
end-to-end synthetic OTLP, SQLite, pricing, Go, report and MCP smoke tests.
The Apple Silicon job also creates a temporary Git tap on the CI runner,
installs a formula pointing to the local archive and runs `brew test`.
It renders a second, **unpublished** formula pointing to the proposed GitHub
Release URL. Candidate artifacts expire after seven days; no release, tag, public
tap, provider credentials or model session is created by this workflow.

## Build and test locally (native target only)

Requires the pinned Rust toolchain, Git, Python 3.11+ and appropriate native
build tools. On macOS 15 Apple Silicon:

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0
TARGET=aarch64-apple-darwin
cargo build --release --locked -p aiseeu-cli --target "$TARGET"
# Install the checksum-pinned cargo-cyclonedx 0.5.10 as in distribution.yml.
python3 scripts/prepare_release_evidence.py --target "$TARGET" --output /tmp/aiseeu-evidence
python3 scripts/package_candidate.py --target "$TARGET" --evidence-dir /tmp/aiseeu-evidence --output /tmp/aiseeu-dist
```

On Ubuntu 22.04 x86-64 use `TARGET=x86_64-unknown-linux-gnu` and omit the
macOS deployment setting. The archive names are tied to the Cargo workspace
version. Compare the SHA-256 sidecar with the archive before extraction
(`shasum -a 256 -c ARCHIVE.sha256` on macOS or `sha256sum -c ARCHIVE.sha256`
on Linux, from the archive directory). The sidecar checks corruption, not
publisher authenticity.

To render the proposed formula (macOS arm64 only):

```sh
python3 scripts/render_homebrew.py \
  --archive /tmp/aiseeu-dist/aiseeu-0.1.0-alpha.2-aarch64-apple-darwin.tar.gz \
  --output /tmp/aiseeu-dist/aiseeu.rb
```

Use `--local` only for a temporary test tap; the rendered production-style
formula includes the actual archive SHA-256 and a proposed versioned URL.
Do not publish it until the approved release contains that exact archive.

See [provenance and native evidence](PROVENANCE.md) for the manual attestation gate and its limitations.

## Install a prebuilt review candidate with Homebrew

For a supported Apple Silicon Mac, follow the [Homebrew candidate and release handoff](HOMEBREW.md). The CI artifact can be installed using Homebrew without compiling Rust. The public tap command below remains unavailable until release and tap publication.

## Proposed public distribution (not yet available)

1. Review dependency licenses/notices, vulnerabilities, privacy and signing
   and approve the exact source commit. Validate authenticated agent sessions
   and the real pilot. Build on the approved release commit, re-run all checks.
2. Create the approved tag `v0.1.0-alpha.2` and GitHub pre-release with exact
   native archives, checksums, complete license notices, provenance and release notes.
3. Use the dedicated [geomichelon/homebrew-tap](https://github.com/geomichelon/homebrew-tap) repository (created, with a review-only formula). Run its manual release validation workflow to test the actual approved release archive and stage the formula. Publish a reviewed `Formula/aiseeu.rb`, then verify public installation on a clean supported Mac.
4. After approval, the expected install experience is:

```sh
brew tap geomichelon/tap
brew install geomichelon/tap/aiseeu
aiseeu --version
aiseeu demo
```

A Git tag alone is insufficient: the exact archives and SHA-256 values must
match the tap formula. For updates, approve a new version, rebuild and attach
new assets, regenerate the formula using the new archive, then review the tap
commit. Users can subsequently use `brew update` and `brew upgrade aiseeu`.
Community remains Apache-2.0 and local-first. See [release plan](RELEASE_PLAN.md)
for the remaining gates.
