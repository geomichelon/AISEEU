#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Fresh, disposable lab only; no real provider calls.
set -eu
cd "$(dirname "$0")"
command -v aiseeu >/dev/null || { echo "Install AISeeU first (see README)."; exit 1; }
command -v curl >/dev/null || { echo "curl is required."; exit 1; }
[ ! -e .git ] && [ ! -e .aiseeu ] || { echo "Use a fresh extraction; no existing workspace overwritten."; exit 1; }
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then echo "Extract outside existing Git projects."; exit 1; fi
umask 077
git init -q --template=
git add README.md retry.go go.mod pricing.catalog start.sh emit-fixture.sh
git -c user.name='Northstar Demo' -c user.email='demo@example.invalid' -c commit.gpgsign=false -c core.hooksPath=/dev/null commit -qm 'Synthetic helpdesk baseline'
REV=$(git rev-parse HEAD)
aiseeu init --project pilot
aiseeu configure --callsite generate --file retry.go
cp pricing.catalog .aiseeu/pricing.catalog
sh emit-fixture.sh "$REV" > .aiseeu/synthetic.otlp
# A private, ephemeral loopback receiver; never contacts a provider.
aiseeu ingest serve --project pilot --revision "$REV" --listen 127.0.0.1:0 --db .aiseeu/telemetry.sqlite > .aiseeu/receiver.log 2>&1 &
PID=$!
trap 'kill "$PID" 2>/dev/null || true; wait "$PID" 2>/dev/null || true' EXIT
trap 'exit 1' HUP INT TERM
URL=''
for n in 1 2 3 4 5 6 7 8 9 10; do
  URL=$(sed -n 's/.*\(http:\/\/127\.0\.0\.1:[0-9][0-9]*\/v1\/traces\).*/\1/p' .aiseeu/receiver.log | head -n 1)
  [ -n "$URL" ] && break
  kill -0 "$PID" 2>/dev/null || { cat .aiseeu/receiver.log; exit 1; }
  sleep 1
done
[ -n "$URL" ] || { echo "Receiver failed to start"; exit 1; }
curl --noproxy '*' --fail --silent --show-error --max-time 10 -H 'Content-Type: application/x-protobuf' --data-binary @.aiseeu/synthetic.otlp "$URL" > /dev/null
curl --noproxy '*' --fail --silent --show-error --max-time 10 "${URL%/v1/traces}/health" | grep 'unique_attempts=2'
kill "$PID" 2>/dev/null || true
wait "$PID" 2>/dev/null || true
trap - EXIT
aiseeu analyze
aiseeu dashboard --no-open
printf '\nOffline lab ready. Run aiseeu dashboard to open it.\n'
