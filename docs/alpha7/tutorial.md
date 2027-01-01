# A7-01 offline tutorial

Use the development branch and a trusted local Git installation. The examples
require the pinned Rust toolchain, cached Cargo dependencies and Python 3.
Run the shell blocks in order from the AISeeU checkout in one disposable
shell. Nothing in the synthetic project needs to run. The exercise makes no
provider calls.

## Create a committed fixture

```sh
set -eu
umask 077
export CARGO_NET_OFFLINE=true AISEEU_KEYCHAIN=0
cargo build --locked -p aiseeu-cli
BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/aiseeu"
demo=$(mktemp -d)
cd "$demo"
git init -q --template=
cat >gateway.py <<'PY'
# aiseeu:callsite generate
client.responses.create(x)
model = "gpt-4o"
PY
cat >litellm.yaml <<'YAML'
model_list:
  - model_name: chat
    litellm_params:
      model: openai/gpt-4o
    model_info:
      modality: text
  - model_name: vision
    litellm_params:
      model: openai/gpt-image-1
  - model_name: vision
    litellm_params:
      model: os.environ/DYNAMIC_ROUTE
YAML
cat >aiseeu-models.json <<'JSON'
{
  "schema": "aiseeu.models.v1",
  "models": [
    {"provider": "google", "model": "veo-3.0-generate-001", "modality": "video"},
    {"provider": "openai", "model": "ft:private-fixture"}
  ]
}
JSON
git add -- gateway.py litellm.yaml aiseeu-models.json
git -c user.name=Fixture -c user.email=offline@example.invalid \
    -c commit.gpgsign=false commit -qm "Synthetic discovery fixture"
"$BIN" init --project pilot
"$BIN" discover --write-checkpoint --format json
"$BIN" discover --checkpoint --format json
```

For a custom Cargo target directory, set `BIN` to its absolute `debug/aiseeu`
path. Compare `model_discovery.configuration` across both scans. Expect five
entries. The video model and `chat` have exact configured targets. Both
`vision` rows are ambiguous, including the one with a known model. The private
ID is unresolved. Its value stays hidden. The checkpoint counts apply to
the cacheable scanners. Configuration is rebuilt from the pinned Git blobs.

## Review one synthetic private identity

For this fixture, the owner knows the exact ID and approves one assertion for
the current project and revision. In a real project, review the scope and
identifier locally before making any assertion. Never commit the map. The
example creates a new file and refuses to overwrite an existing one.

```sh
python3 - <<'PY'
import hashlib, json, os, subprocess
revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
digest = hashlib.sha256(b"openai/ft:private-fixture").hexdigest()
fd = os.open(".aiseeu/model-map.json", os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
with os.fdopen(fd, "w") as out:
    json.dump({"schema": "aiseeu.model-map.v1", "project": "pilot",
               "revision": revision, "owner_reviewed": True,
               "models": [{"provider": "openai", "identity_sha256": digest}]}, out)
PY
"$BIN" discover --checkpoint --model-map .aiseeu/model-map.json --format json
"$BIN" models correlate --model-map .aiseeu/model-map.json
"$BIN" intelligence prepare --file gateway.py --model-map .aiseeu/model-map.json --apply
git diff --exit-code HEAD -- gateway.py litellm.yaml aiseeu-models.json
```

Expect `reviewed_custom_identity`, provider `openai`, `assertion_index` 1 and
a null model. The shared GPT-4o literal and route appear separately under
`references` and `configuration_references`. Without saved activity,
`no_identity_match` leaves usage unknown. The final prepare command creates
a private snapshot. It contains neither the custom ID nor its digest.

To inspect the prepared table interactively, run `"$BIN" dashboard --live`
locally, open the private session and choose **Engineering intelligence →
Configured models and gateway candidates**. Keep the session URL private.
Alternatively restart the configured project MCP server and request
`get_model_intelligence` with `{"view":"configuration","limit":5}`. Compare
the file, entry, blob, status and modality against the CLI. See the
[contract](../development/EXTENDED_MODEL_DISCOVERY.md) for limits and roles.

## Optional Archmazing pilot requires separate approval

1. Obtain the owner's authorization for a specific trusted local repository,
   exact commit, eligible directories and private reviewer. Confirm that the
   bounded whole-tree scan is within the approved scope. If any relevant path,
   including a known credential file, falls outside scope, use an approved
   sanitized fixture instead. The scanner has no general path exclusion flag.
2. Confirm the Git root and commit before and after the run. From a clean,
   trusted shell without provider credentials, run only the development binary
   with `discover --format json`. Keep output local. Do not initialize a
   workspace, write a checkpoint, load a map, run application code, inspect
   secrets or contact any service.
3. Have the owner compare declared counts, ambiguity, unknown modality and
   partial coverage locally. Share only approved aggregate counts. Omit paths,
   identifiers, aliases, revision, blobs and raw reports from public evidence.
   Stop if scope changes. Runtime routing, usage, availability and cost require
   separate evidence and authorization.

No private Archmazing checkout or live provider was used in this tutorial.
