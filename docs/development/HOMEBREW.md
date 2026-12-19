# Homebrew candidate and release handoff

## Status

The integrated alpha.2 candidate at `f5ab6233a41627e9dbb96a6e0e91956cef6a28e6` passed the [distribution CI](https://github.com/geomichelon/AISEEU/actions/runs/50461172239), including its temporary tap install and `brew test` on macOS 15 Apple Silicon. These are unsigned review artifacts, not a GitHub Release. The public [official Homebrew tap](https://github.com/geomichelon/homebrew-tap) exists with the exact review-only formula and a manual release-validation workflow. The review file is not installable via the public tap. Do not activate the public formula before release approval.

## Install today: prebuilt candidate via a temporary local Homebrew tap

Requirements: macOS 15 or later on Apple Silicon, Homebrew, Git, Python 3.11+. Rust/Cargo and Xcode are not needed for this prebuilt installation.

1. Open the exact successful [CI run](https://github.com/geomichelon/AISEEU/actions/runs/50461172239) while signed in to GitHub. Download the **aiseeu-candidate-aarch64-apple-darwin** artifact ZIP. It expires December 26, 2026. If it expires, use a freshly reviewed successful run and its exact matching source revision rather than stale checksums.
2. In a terminal, create a new, private directory. Adjust the ZIP path if your download is elsewhere. The ZIP contains the tar archive, checksum and proposed formula. Keep the archive at this path for the local tap.

```sh
WORK=$(mktemp -d "$HOME/aiseeu-review.XXXXXXXX")
unzip "$HOME/Downloads/aiseeu-candidate-aarch64-apple-darwin.zip" -d "$WORK/dist"
git clone https://github.com/geomichelon/AISEEU.git "$WORK/source"
git -C "$WORK/source" checkout --detach f5ab6233a41627e9dbb96a6e0e91956cef6a28e6
ARCHIVE="$WORK/dist/aiseeu-0.1.0-alpha.2-aarch64-apple-darwin.tar.gz"
(cd "$WORK/dist" && shasum -a 256 -c "$(basename "$ARCHIVE").sha256")
```

3. Render a verified formula with the local archive URL and create the disposable tap. The renderer checks archive membership, build/evidence metadata, and SHA-256. The sidecar is an integrity check, not independent publisher authentication. Only use the trusted CI run above.

```sh
python3 "$WORK/source/scripts/render_homebrew.py" \
  --archive "$ARCHIVE" --local \
  --output "$WORK/tap/Formula/aiseeu.rb"
git -C "$WORK/tap" init -b main
git -C "$WORK/tap" add Formula
git -C "$WORK/tap" -c user.name="AISeeU review" \
  -c user.email="review@example.invalid" -c commit.gpgsign=false \
  commit -m "Install reviewed alpha.2 candidate"
brew tap geomichelon/aiseeu-review "$WORK/tap"
brew install geomichelon/aiseeu-review/aiseeu
brew test geomichelon/aiseeu-review/aiseeu
aiseeu --version
aiseeu demo
```

If a different AISeeU formula is already installed, inspect `brew list --versions aiseeu` and `command -v aiseeu` first; don't overwrite or uninstall it without review. Expected version: `aiseeu 0.1.0-alpha.2`. The demo is synthetic and uses no model credentials. The local review tap will not automatically receive published updates.

## Public install and upgrade (after publication)

Once the exact release assets and the public tap have been published and checked on a clean supported Mac:

```sh
brew install geomichelon/tap/aiseeu
aiseeu --version
aiseeu demo
brew update
brew upgrade geomichelon/tap/aiseeu
```

No public installation is available yet. If moving from a review tap, first verify which formula is installed, then uninstall that specific candidate and untap `geomichelon/aiseeu-review` before installing the public formula. Preserve project workspaces and review version migration notes.

## Maintainer handoff (gated)

- Complete authentic Claude Code/Codex sessions, authorized vendor checks, the approved pilot and supply-chain/provenance review as specified in [Release plan](RELEASE_PLAN.md).
- Review/merge the integrated PR, build exact approved source from main, verify candidate archives, checksums and attestations. Approve the versioned tag and create a GitHub **pre-release**, attaching the exact archives and checksum sidecars. A tag alone is insufficient.
- The dedicated [tap repository](https://github.com/geomichelon/homebrew-tap) exists. Run its manual **Prepare verified release formula** workflow after publication, specifying the version and exact approved commit. After it verifies the public release, tag, archive, attestation and Homebrew install/test, review the generated artifact and publish `Formula/aiseeu.rb` through a reviewed PR. Never activate a review formula from a different build, a moving branch or a temporary URL.
- On a clean supported Mac, run the public install, `brew test geomichelon/tap/aiseeu`, version and demo checks. Verify upgrades against a later published version when available.
- Only after these checks mark public distribution as available in the README, walkthrough and slides. macOS ARM64 is the implemented Homebrew target; the Linux x86-64 archive is a separate candidate, not a Homebrew formula target.

The release/tap publication requires an authenticated maintainer with GitHub repository creation and release permissions. CI and the review branch do not publish automatically.
