# Northstar Helpdesk

A small fictional Go support application for inspecting a retry policy, model costs and evidence linked to committed code. No Go compiler, API key, Python or real model call is needed for the lab.

1. Install the matching [AISeeU Community preview](https://github.com/geomichelon/AISEEU#install-aiseeu) (or the public Homebrew release once published).
2. Extract the ZIP into a new folder outside other Git projects. Open Terminal in the extracted folder.
3. Run:

```sh
sh start.sh
aiseeu dashboard
```

The starter creates a Git baseline, initializes a private AISeeU workspace, configures the included Go callsite, and sends two fictional attempts (a timeout followed by a successful retry) to a temporary loopback receiver. No external calls. The included rates are invented. Expected: two observed attempts, one timeout-related retry, USD 0.200004 known estimated cost and USD 0.100002 estimated retry cost. Real costs and verified savings are unknown.

Try `aiseeu discover`, `aiseeu instrument --preview`, `aiseeu scan`, `aiseeu analyze`, and `aiseeu report --format markdown`. To use an installed coding agent, run `aiseeu integrate claude --apply` or `aiseeu integrate codex --apply`, restart it in this folder, and ask AISeeU for the evidence and a validation plan without editing code.

The starter is for a fresh extraction only and never overwrites an existing Git/AISeeU workspace. Review the small scripts before running.
