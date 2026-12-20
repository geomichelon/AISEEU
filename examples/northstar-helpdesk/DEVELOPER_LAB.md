# Contributor lab — reproducible offline test

> This is a technical acceptance test for contributors, not the normal installation or onboarding flow. For first-time use, return to [the example overview](README.md).

Northstar Helpdesk is a fictional support application. This is a small Go
fixture, not a functioning support service or a real model SDK.

## Requirements

- AISeeU review candidate `0.1.0-alpha.2`, built from the verified
  [source revision](https://github.com/geomichelon/AISEEU/tree/513e3d52813903ea4376c6326cf43088d37e6e47)
  (see [the tutorial](https://github.com/geomichelon/AISEEU/blob/main/docs/USAGE_TUTORIAL.md)).
- Git, Python 3.11+, Unix-like evaluation host.
- Optional Go 1.22+ for the mock-only Go tests.

No model credentials, dependencies outside the Python/Go standard libraries,
or provider subscriptions are required. The sample price file is invented.

## Try the Go application logic (optional)

```sh
go test ./...
```

The mock tests cover retry-then-success and the retry limit. No provider is called.
The synthetic telemetry generated below is a separate reproducible fixture, not
telemetry from these Go tests.

## Prepare the local AISeeU example

Set BINARY to the absolute path of the reviewed AISeeU executable (or obtain
it with `command -v aiseeu` if it is already on PATH).

```sh
BINARY="$(command -v aiseeu)"
LAB=$(mktemp -d)
python3 prepare_demo.py prepare --binary "$BINARY" --output "$LAB/session"
python3 prepare_demo.py verify --binary "$BINARY" --output "$LAB/session"
cat "$LAB/session/expected.md"
```

The helper copies the Go source into a new private Git repository, starts a
loopback-only receiver, sends two invented OTLP spans plus a replay, and
verifies the deterministic report and database integrity. The fixture project
ID is `pilot` (an internal synthetic contract), independent of the example's name.
It creates golden files outside the agent's working repository and prints MCP
registration commands. It never registers clients or makes model calls.

Expected: two unique attempts, one timeout-related retry, estimated cost
USD 0.200004 and retry estimate USD 0.100002, known-cost coverage 2/2.
Actual charges and verified savings are unknown. This differs from the
standalone `aiseeu demo` fixture.

To inspect discovery, run the following in a subshell so your original directory
is retained:

```sh
(cd "$LAB/session/repo" && "$BINARY" discover && "$BINARY" instrument --preview)
```

For Claude Code/Codex, follow the exact printed registration commands after
checking name conflicts; restart the client in the fixture repo. For the prompt,
verification and removal procedure, see the tutorial. An authenticated coding
client may transmit evidence and incur its own subscription/usage charges.

The fixture source, price catalog and helper logic are adapted from the
Apache-2.0 acceptance suite at the pinned revision. No third-party service is
represented by the invented model identifier.
