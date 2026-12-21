# macOS Developer ID signing and notarization (maintainers only)

Alpha.2 remains immutable and is **not** Apple-notarized. The optional Alpha.3
candidate workflow signs the standalone ARM64 executable and submits it to
Apple before generating archive hashes, SBOM attestations and Homebrew metadata.
It never creates a GitHub Release or updates the tap automatically.

## One-time account setup

1. Use an active Apple Developer Program membership. The Account Holder creates
   a **Developer ID Application** certificate (not Apple Development or
   Developer ID Installer). Generate a CSR in Keychain Access, upload it to
   Certificates, download and import the certificate, then export that
   certificate and its associated private key as a password-protected P12.
2. In App Store Connect, Users and Access > Integrations > App Store Connect API,
   create a dedicated **Team Key** with the least role that supports notarization
   (Developer is normally sufficient). Individual keys do not support notarytool.
   Download the P8 once and retain its Key ID and Issuer ID securely.
3. On GitHub, create an environment named `apple-notarization` under Settings >
   Environments. Restrict deployments to main and configure required reviewers
   if appropriate. Keep `unsigned-ci` free of signing secrets. Never add Apple
   credentials as repository-wide or organization-wide credentials.

Add the following **environment secrets** (never commit or paste them into chat):

| Secret | Value |
| --- | --- |
| APPLE_CERTIFICATE_P12_BASE64 | Base64 of exported P12 |
| APPLE_CERTIFICATE_PASSWORD | P12 export password |
| APPLE_SIGNING_IDENTITY | Exact Developer ID Application common name or identity SHA-1 |
| APPLE_NOTARY_KEY_BASE64 | Base64 of dedicated Team API P8 |
| APPLE_NOTARY_KEY_ID | App Store Connect key ID |
| APPLE_NOTARY_ISSUER_ID | App Store Connect issuer ID |

On macOS, `base64 -i /path/to/cert.p12 | pbcopy` (and likewise for the P8)
copies only the encoded file to the clipboard for direct entry into GitHub.
Base64 is encoding, not encryption. Clear the clipboard afterward and store
original files securely. Rotate or revoke credentials if compromised.

## Candidate and verification

Once the changes are reviewed, merged and all ordinary CI passes, dispatch
the distribution workflow on official main only:

```sh
gh workflow run distribution.yml --repo geomichelon/AISEEU --ref main -f attest=true -f notarize=true
```

No credentials are used for pull requests or normal unsigned builds. The
signed executable is submitted in a temporary ZIP; Apple must return
Accepted. The runner destroys the temporary keychain and files. Standalone
executables cannot have a staple attached directly; Gatekeeper can retrieve
the online ticket. The released archive is still a tar.gz, containing the
identical signed binary. If offline ticket availability is required, introduce
a separately verified signed and stapled installer or disk image in a later
distribution change.

Review the candidate's APPLE-NOTARIZATION.json (submission ID, status and
signed binary SHA-256) alongside the archive checksum and GitHub attestations.
Do not release if any verification fails. In a clean macOS 15+ ARM64 session
with normal Gatekeeper settings, install the candidate Cask from its approved
release URL and verify that `aiseeu --version`, `aiseeu demo`, and MCP startup
work without a manual security exception. Verify `codesign --verify --strict
--verbose=2 /opt/homebrew/bin/aiseeu`. The GitHub attestations alone do not
prove Apple notarization. Do not use quarantine removal as acceptance.

References: [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution),
[Apple API keys](https://developer.apple.com/documentation/appstoreconnectapi/creating-api-keys-for-app-store-connect-api).
