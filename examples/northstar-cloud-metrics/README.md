# Northstar Cloud Metrics

A fictional JavaScript service for trying the Community Connector Builder, local
dashboard and Cloudflare reference contract. No Node.js, Bash, Python, SQL,
provider credentials or real cloud account is needed.

Install the matching [AISeeU Community preview](https://github.com/geomichelon/AISEEU#install-aiseeu)
(or the public Homebrew release once published). Git must be installed.

**Without downloading anything:** from a directory outside existing Git projects:

```sh
aiseeu example run northstar-cloud-metrics
cd northstar-cloud-metrics
aiseeu dashboard
```

**From this ZIP:** extract into a fresh folder outside existing Git projects, open
Terminal in that extracted folder and run:

```sh
aiseeu example run northstar-cloud-metrics --here
aiseeu dashboard
```

The CLI creates two synthetic sources (custom HTTPS and Cloudflare), validates and
imports fictional snapshots. The dashboard shows source-specific request counts,
estimated costs and available performance metrics. Cloudflare's fixture contains
sampled counts and estimated cost only. Source totals must not be added.

Try `aiseeu connector status`, `aiseeu connector report custom-northstar`,
`aiseeu connector report cloudflare`, and `aiseeu analyze`. To test MCP, register
an installed Claude Code or Codex client with `aiseeu integrate claude --apply`
or `aiseeu integrate codex --apply`, restart the client in this folder, and ask
it to compare sources and generate a connector template.

Provider sync is blocked in this synthetic project. For real Cloudflare use your
own Git project, authorized local token, `aiseeu init`, `aiseeu connect cloudflare`,
`aiseeu sync cloudflare` and `aiseeu dashboard`. Live validation is pending.
Use a fresh folder for each run; the command never overwrites existing projects.
