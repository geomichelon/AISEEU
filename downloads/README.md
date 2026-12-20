# AISeeU example projects

Install the [matching AISeeU preview](../README.md#install-aiseeu). Both projects
are embedded in the binary, so downloading ZIPs is optional. Git is required,
but no Bash, Python, SQL, Go, Node.js, cloud credentials, or paid inference is needed.

From a directory outside existing Git projects:

```sh
aiseeu examples
aiseeu example run northstar-helpdesk
cd northstar-helpdesk
aiseeu dashboard
```

Or choose `northstar-cloud-metrics` instead. The command creates and initializes
a new project, loads synthetic evidence, and generates the dashboard. It does
not overwrite an existing project.

## ZIP downloads (optional)

- [Northstar Helpdesk ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-helpdesk.zip) — [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-helpdesk.zip).
- [Northstar Cloud Metrics ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) — [GitHub file](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip).

Extract a ZIP into a fresh folder outside existing Git repositories. In Terminal
inside the extracted folder run `aiseeu example run northstar-helpdesk --here`
or `aiseeu example run northstar-cloud-metrics --here`, then `aiseeu dashboard`.
The extracted source must match the installed candidate. If the raw link fails,
click **Download raw file** on the GitHub file page. Provider sync is blocked
in these fictional projects. The public Homebrew formula is not published yet.
