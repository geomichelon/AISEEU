#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Only run on a trusted macOS runner with explicitly provided signing credentials.
set -euo pipefail
umask 077
[[ "$(uname -s)" == Darwin && $# == 2 ]] || { echo "Expected macOS, binary and evidence path" >&2; exit 1; }
binary="$1"
evidence="$2"
test -f "$binary"
: "${APPLE_CERTIFICATE_P12_BASE64:?Missing certificate}"
: "${APPLE_CERTIFICATE_PASSWORD:?Missing certificate password}"
: "${APPLE_SIGNING_IDENTITY:?Missing Developer ID Application identity}"
: "${APPLE_NOTARY_KEY_BASE64:?Missing notary team API key}"
: "${APPLE_NOTARY_KEY_ID:?Missing notary key ID}"
: "${APPLE_NOTARY_ISSUER_ID:?Missing notary issuer ID}"
tmp=$(mktemp -d)
keychain="$tmp/signing.keychain-db"
cleanup() {
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf "$tmp"
}
trap cleanup EXIT
password=$(openssl rand -hex 32)
printf '%s' "$APPLE_CERTIFICATE_P12_BASE64" | base64 -D > "$tmp/certificate.p12"
printf '%s' "$APPLE_NOTARY_KEY_BASE64" | base64 -D > "$tmp/AuthKey.p8"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$tmp/certificate.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
# Match only a Developer ID Application identity in the temporary keychain.
security find-identity -v -p codesigning "$keychain" | grep -F 'Developer ID Application:' | grep -F -- "$APPLE_SIGNING_IDENTITY" >/dev/null
codesign --force --options runtime --timestamp --keychain "$keychain" --sign "$APPLE_SIGNING_IDENTITY" "$binary"
codesign --verify --strict --verbose=2 "$binary"
ditto -c -k --keepParent "$binary" "$tmp/submission.zip"
xcrun notarytool submit "$tmp/submission.zip" --key "$tmp/AuthKey.p8" --key-id "$APPLE_NOTARY_KEY_ID" --issuer "$APPLE_NOTARY_ISSUER_ID" --wait --timeout 30m --output-format json > "$tmp/result.json"
python3 - "$binary" "$tmp/result.json" "$evidence" <<'PY'
import hashlib, json, pathlib, sys, uuid
binary, result, evidence = map(pathlib.Path, sys.argv[1:])
response = json.loads(result.read_text())
if response.get("status") != "Accepted":
    raise SystemExit("Apple notarization not accepted; inspect submission in notarytool history.")
submission = str(uuid.UUID(response["id"]))
evidence.write_text(json.dumps({
    "schema": "aiseeu.apple-notarization.v1",
    "status": "Accepted",
    "submission_id": submission,
    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
    "ticket": "online"
}, indent=2) + "\n")
print("Apple notarization accepted:", submission)
PY
