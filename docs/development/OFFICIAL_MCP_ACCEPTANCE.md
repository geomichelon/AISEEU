# Official CLI MCP acceptance

This is a synthetic, credential-free **client transport** test. It does not
exercise model reasoning, customer telemetry, Archmazing, or paid API calls.
The fixture contains a synthetic Go commit and two OTLP attempts (one timeout
and one confirmed retry), ingested into a temporary SQLite database.

## Automated checks

The separate Official MCP client acceptance workflow installs pinned official
CLI packages (Codex 0.178.0 and Claude Code 2.1.351) and tests each independently.
Its job conclusions and logs, rather than the presence of this document,
determine whether each check passed.

- Codex: register stdio MCP in an isolated home, start the official app-server,
  inspect the six discovered tools and directly invoke get_report through an
  ephemeral thread without starting a model turn. Assert the synthetic report:
  total estimated cost 200004 micro-USD; confirmed-retry estimated cost 100002
  micro-USD; verified savings unknown.
- Claude Code: register a local-scope stdio server and require a positive
  connection status from the official CLI's mcp get command. This does not
  establish discovery or tool invocation by a model.
- Both: check that the SQLite bytes and synthetic Git worktree did not change.
  The script passes an allowlisted environment and a fresh home to clients;
  no API keys are supplied. The workflow is not a general network isolation test.

Run locally with the official CLI versions installed, Python 3, Git and the
repository's pinned Rust toolchain:

```sh
cargo build --locked -p aiseeu-cli
python3 tests/smoke_official_mcp.py codex
python3 tests/smoke_official_mcp.py claude
```

See the [Codex app-server API](https://developers.openai.com/codex/app-server/)
and [Claude Code MCP docs](https://code.claude.com/docs/en/mcp). A failed check
must be investigated, not converted into a success or skipped silently.

## Remaining authenticated agent acceptance (manual)

Use the [alpha acceptance protocol](ALPHA_ACCEPTANCE.md) to prepare a persistent synthetic fixture and independently verify both model sessions. After reviewing and authorizing the fixture data and provider costs, configure
the local MCP server using the absolute-path examples in [Reports and MCP](REPORTS_MCP.md),
with a synthetic database and committed Go source. In each authenticated client,
start a new session and submit:

> Use only AISeeU MCP to retrieve the retry-cost finding and its evidence.
> Identify the exact committed source location, observation/retry counts,
> estimated total and retry costs, and the limits of the evidence. Propose a
> measurable validation plan without changing any files or calling an LLM provider
> through the application. Do not claim actual charges or verified savings.

Require actual MCP tool calls in the client transcript, the correct source
revision and finding, the expected synthetic totals above, explicit distinction
between estimates and billing/savings, and no source changes. Record the client
version, commit, outcome and redacted transcript. Do not put authentication
tokens or unsanitized customer data in Git. An absent login or unexecuted model
turn remains **not validated**, not a pass. Archmazing data and any paid
baseline/candidate experiment are separate approval-gated checks.
