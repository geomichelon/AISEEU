# Northstar Helpdesk

A fictional Go support application for inspecting retries, costs and committed code.
No Go compiler, API key, Python, Bash or real model call is needed.

Install the matching [AISeeU Community preview](https://github.com/geomichelon/AISEEU#install-aiseeu)
(or the public Homebrew release once published). Git must be installed.

**Without downloading anything:** from a directory outside any Git repository, run:

```sh
aiseeu example run northstar-helpdesk
cd northstar-helpdesk
aiseeu dashboard
```

**From this ZIP:** extract into a fresh folder outside existing Git projects, open
Terminal in that extracted folder and run:

```sh
aiseeu example run northstar-helpdesk --here
aiseeu dashboard
```

AISeeU initializes a Git baseline and private workspace, creates two fictional
attempts (one timeout followed by a successful retry) and uses the included
invented pricing catalog. The estimated total is USD 0.200004 and the estimated
retry cost is USD 0.100002. No real charges or verified savings are implied.
The dashboard and MCP explicitly mark the data as synthetic; provider sync is blocked.

Try `aiseeu discover`, `aiseeu instrument --preview`, `aiseeu scan`, `aiseeu analyze`
and `aiseeu report --format markdown`. For an installed coding agent run
`aiseeu integrate claude --apply` or `aiseeu integrate codex --apply`, restart it
in this folder, and ask for the evidence and a validation plan.

Use a fresh folder for each run; the command never overwrites existing projects.
