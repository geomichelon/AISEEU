#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Offline Connector Builder lab. Do NOT sync its fictional endpoints.
set -eu
cd "$(dirname "$0")"
command -v aiseeu >/dev/null || { echo "Install AISeeU first (see README)."; exit 1; }
[ ! -e .git ] && [ ! -e .aiseeu ] || { echo "Use a fresh extraction; no existing workspace overwritten."; exit 1; }
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then echo "Extract outside existing Git projects."; exit 1; fi
umask 077
git init -q --template=
git add README.md start.sh service.js package.json
git -c user.name='Northstar Demo' -c user.email='demo@example.invalid' -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -qm 'Synthetic cloud metrics baseline'
REV=$(git rev-parse HEAD)
END=$(( $(date +%s) / 3600 * 3600000 ))
START=$(( END - 3600000 ))
aiseeu init --project northstar-metrics
# Generate the manifest using the native builder, not a hand-edited user file.
aiseeu connector template custom-northstar https-json | sed 's|https://example.invalid/metrics|https://metrics.example.org/snapshot|' > .aiseeu/demo-manifest.json
aiseeu connector validate .aiseeu/demo-manifest.json
aiseeu connector install .aiseeu/demo-manifest.json --apply
cat > .aiseeu/demo-snapshot.json <<JSON
{"schema":"aiseeu.connector-snapshot.v1","connector":"custom-northstar","project":"northstar-metrics","revision":"$REV","start_ms":$START,"end_ms":$END,"sampling":"source_declared_complete","rows":[{"provider":"fictional","model":"support-small","requests":20,"failures":1,"p95_ms":1200,"input_tokens":1200,"output_tokens":560,"estimated_usd_micros":"250000"},{"provider":"fictional","model":"support-large","requests":10,"failures":2,"p95_ms":2400,"input_tokens":900,"output_tokens":360,"estimated_usd_micros":"400000"}]}
JSON
aiseeu connector ingest custom-northstar .aiseeu/demo-snapshot.json --apply
# A fictional Cloudflare account only for validating the reference data contract.
printf 'abcdef0123456789abcdef0123456789\nfixture\n1\nyes\n' | aiseeu connect cloudflare
cat > .aiseeu/demo-cloudflare.json <<JSON
{"schema":"aiseeu.connector-snapshot.v1","connector":"cloudflare","project":"northstar-metrics","revision":"$REV","start_ms":$START,"end_ms":$END,"sampling":"sampled","rows":[{"provider":"fictional","model":"support-small","requests":19,"failures":null,"p95_ms":null,"input_tokens":null,"output_tokens":null,"estimated_usd_micros":"240000"}]}
JSON
aiseeu connector ingest cloudflare .aiseeu/demo-cloudflare.json --apply
aiseeu analyze
aiseeu dashboard --no-open
printf '\nOffline lab ready. Run aiseeu dashboard to open it. Do not sync fictional endpoints.\n'
