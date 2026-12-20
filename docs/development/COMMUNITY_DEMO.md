# Community walkthrough — HelpDesk AI (synthetic)
 
This is a fictional support application, represented by the committed Go retry fixture. No service, real users, model calls, paid API, or real charge is implied.

## Native quick start (no downloaded project or scripts)

From outside existing Git repositories with the matching candidate installed:

```sh
aiseeu examples
aiseeu example run northstar-helpdesk
cd northstar-helpdesk
aiseeu dashboard
```

Choose `northstar-cloud-metrics` to explore Connector Builder and Cloudflare fixture evidence. The CLI embeds the projects, seeds synthetic evidence directly and blocks provider sync in those workspaces. No shell script, Python, SQL, Go, Node.js or provider credentials are required; Git is used for the committed baseline. Optional [ZIP downloads](../../downloads/README.md) can be initialized with `aiseeu example run NAME --here`. The older contributor-only fixture workflow below remains useful for testing the OTLP receiver itself.

## Install using Homebrew

The [Homebrew walkthrough](HOMEBREW.md) explains the current prebuilt candidate installation on a supported Apple Silicon Mac. The planned public command is `brew install geomichelon/tap/aiseeu` after release publication. No Rust build is necessary when using a verified native artifact.

## Alternative: build the review candidate from source

```sh
git clone --branch feat/alpha2-integrated-candidate https://github.com/geomichelon/AISEEU.git
cd AISEEU
cargo build --release --locked -p aiseeu-cli
export PATH="$PWD/target/release:$PATH"
aiseeu --version
aiseeu demo
```

This is a development candidate, not a published Homebrew release. Check CI on the exact commit before evaluation.

## Reproduce a local finding

From the AISeeU source checkout:

```sh
BINARY="$(command -v aiseeu)" # from either Homebrew or the source build
ROOT=$(mktemp -d)
FIXTURE="$ROOT/session"
python3 tests/prepare_acceptance.py prepare --binary "$BINARY" --output "$FIXTURE"
REV=$(git -C "$FIXTURE/repo" rev-parse HEAD)
cd "$FIXTURE/repo"
aiseeu discover
aiseeu instrument --preview
aiseeu report retry-cost --project pilot --revision "$REV" --repo "$FIXTURE/repo" --callsite generate --db "$FIXTURE/pilot.sqlite" --catalog "$FIXTURE/synthetic.catalog" --format markdown --file retry.go
```

The fixture golden report verifies two runtime evidence records, USD 0.200004 known estimated cost, USD 0.100002 known retry cost and unknown verified savings. Rates and events are invented. Do not interpret these as billing or actual savings. The standalone `demo` uses a different fixture.

Use exactly the registration commands printed by the preparation helper from the synthetic repo after checking name conflicts, restart the official clients, then ask: "Using only AISeeU tools, explain the retry-cost finding, cite its evidence, distinguish estimate from unknown, and propose a validation plan without editing files." Inspect expected.md independently. Model authentication and provider processing are outside the synthetic preparation.

## Adopt in a real existing or new project

Commit a reviewed baseline first. From the project root:

```sh
aiseeu discover
aiseeu instrument --preview
aiseeu onboard --project helpdesk
aiseeu onboard --project helpdesk --apply
aiseeu doctor
```

Review the selected source; configure a valid marked Go callsite if needed using `aiseeu configure --callsite generate --file retry.go` only if that file/marker actually exists. Supply the approved versioned catalog and staging OTLP exporter; initialize a new pinned workspace when the deployed commit changes.

```sh
aiseeu ingest serve --listen 127.0.0.1:4318
# In a second terminal after approved staging attempts arrive:
aiseeu analyze
aiseeu report --format markdown
aiseeu integrate claude
aiseeu integrate codex
```

Use `--apply` for reviewed integration registration, with official clients already installed. See [onboarding](ONBOARDING.md), [OTLP contract](OTLP_RECEIVER.md), [pricing](PRICING.md), [multilingual source-cost](MULTILINGUAL_SOURCE_COST.md) and [approved patch](APPROVED_INSTRUMENTATION_PATCH.md). Optional [Datadog/Langfuse import](OBSERVABILITY_CONNECTORS.md) uses dedicated databases, explicit vendor authorization, and a dry run before apply. No direct invoice reconciliation, generalized complexity conclusions or automatic optimization are claimed.

## Validate an improvement

Record a baseline; review a proposed change; compare equivalent staging workloads on success, quality, p95 latency, estimated cost per accepted operation and cost coverage. Report actual savings only after authorized measurements and equivalent workload; preserve evidence for both revisions. Real pilot and public distribution remain gated.
