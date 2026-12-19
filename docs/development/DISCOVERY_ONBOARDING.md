# Project Discovery & Onboarding Engine (development increment)

This increment prioritizes existing projects. Install AISeeU once, and work from any trusted committed Git repository. It adds an offline discovery command and an explicit local onboarding plan to the existing Alpha foundation. This development branch is not a new published package.

## Start without changing anything

```sh
cd /path/to/existing/repository
aiseeu discover
aiseeu discover --format json
aiseeu onboard --project myapp-staging
```

Discovery works before initialization. It inventories committed Go, Python, Node and Rust manifests and identifies **dependency hints** for Gemini, OpenAI, Anthropic, Replicate, OpenTelemetry, Datadog, Langfuse and LangChain. Node package.json dependency keys are parsed; other supported manifests use bounded lexical matching, not full dependency resolution. The same command checks up to 16 committed Go files for supported explicit markers and unmarked selector counts. It favors gateway/retry/provider/generation-related paths, then sorts lexically. Results include source revision, manifest paths, candidate lines, coverage, explicit partial status and a recommended command when one uniquely supported callsite exists in a complete inspected scope.

No actual provider use, runtime telemetry, pricing, exporter readiness or model permissions are inferred. The engine never sends data, invokes a model, runs application code, traverses untracked files, follows symlinks or reads arbitrary secret files. The JSON schema is `aiseeu.discovery.v1`. Only trusted local Git installations and repositories are supported; Git subprocess output is bounded, not a general-purpose sandbox or wall-clock timeout.

## Apply only after reviewing the plan

```sh
aiseeu onboard --project myapp-staging --apply
aiseeu doctor
```

Default onboarding is a dry run. Apply creates the private ignored workspace through the same existing initialization path and selects a single fully supported explicit committed marker only if every eligible Go file was inspected, no scan failed, and exactly one marker exists. Otherwise it creates the workspace with no selection; the developer must review the report and use explicit `aiseeu configure --callsite ID --file REL.go`. Existing workspaces are refused, not overwritten. No marker or source/exporter changes are generated or applied. Pricing remains owner-reviewed and real telemetry is not synthesized.

Continue with the existing [onboarding contract](ONBOARDING.md): configure pricing, approved staging OTLP, doctor, scan/reports and explicit Claude Code/Codex registration. For a new application, commit the initial source first, then follow the same steps.

## Bounds and limitations

- Git tree output: 2 MiB. Manifest content: up to 32 regular files at 64 KiB each. Go scan: up to 16 candidate files, existing per-file parser limits, up to 1,024 markers overall; up to 32 candidates shown in report.
- Unsupported paths, symlink/gitlink entries, malformed/oversized manifests and failed scans produce partial coverage or a clear failure. No repository-wide proof if partial, no auto-selection in partial Go scope.
- Dependency aliases are static and intentionally incomplete. A hint does not imply a paid account, live provider, installed dependency, configured exporter, compatible OTLP stream or implemented vendor adapter.
- No automatic historical import, billing reconciliation, direct Datadog/Langfuse/LangChain adapters, broad architecture analysis or instrumentation changes.

## Validation

The existing onboarding smoke now exercises discovery before workspace creation, JSON output, provider/observability hints, ignored secret contents, dry-run, explicit apply, no-overwrite, original source/DB/report checks, duplicate markers, scan limits and stale revision rejection. The application registry has a pure matching test. Actual Archmazing staging and authenticated model sessions remain separate acceptance gates.
