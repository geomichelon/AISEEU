# Northstar Cloud Metrics

A fictional JavaScript service for trying the Community Connector Builder, the dashboard and the Cloudflare reference contract. No Node.js, API keys, Python, SQL or real cloud account is needed for this offline lab.

1. Install the matching [AISeeU Community preview](https://github.com/geomichelon/AISEEU#install-aiseeu) (or the public Homebrew release once published).
2. Extract the ZIP into a fresh folder outside other Git projects. Open Terminal in that folder.
3. Run:

```sh
sh start.sh
aiseeu dashboard
```

The starter creates a Git baseline, generates and validates a custom connector manifest, registers two synthetic sources and imports fictional metrics. The dashboard shows source-specific requests, estimated cost and available performance data. Cloudflare's fixture shows sampled request counts and estimated cost only. Sources may overlap; their costs must not be added. No external API is contacted, and real charges are unknown.

Try:

```sh
aiseeu connector status
aiseeu connector report custom-northstar
aiseeu connector report cloudflare
aiseeu analyze
```

To test the MCP, run `aiseeu integrate claude --apply` or `aiseeu integrate codex --apply` with the relevant client installed. Restart the client in this folder and ask it to compare the saved sources, distinguish unknowns and generate a custom connector template. No provider credentials or model calls are needed for the fixture itself; the coding agent may require its own account.

**Do not run sync in this lab:** its endpoints/account are fictional and immutable. For real Cloudflare, initialize AISeeU in your own trusted Git project, supply an authorized local CLOUDFLARE_API_TOKEN, run `aiseeu connect cloudflare`, then `aiseeu sync cloudflare` and `aiseeu dashboard`. Real provider compatibility is pending staging validation.

The starter is for a fresh extraction only. Review the script before running.
