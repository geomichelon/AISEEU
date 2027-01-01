# Incremental committed discovery checkpoints — alpha.6 candidate

This opt-in local increment extends the existing bounded discovery scanner. It does not change the published alpha.5 package, activate connectors, execute project code, fetch history, read environment values, or contact providers.

```sh
aiseeu init                         # existing explicit onboarding, once
aiseeu discover --write-checkpoint --format json
aiseeu discover --checkpoint --format json
# Optionally require the checkpoint's exact base commit:
aiseeu discover --checkpoint --since FULL_LOWERCASE_SHA --format json
```

`--checkpoint` reads/reuses without writing. `--write-checkpoint` explicitly reads/reuses and atomically replaces `.aiseeu/discovery-checkpoint.json`. Both require an existing private `.aiseeu` and regular bounded `config.toml`; they never create a partial onboarding workspace. Options may be ordered freely; duplicate/unknown options fail. Existing `discover` and delta-only `discover --since SHA` retain their semantics and perform no checkpoint writes. The checkpoint scan reports the current full bounded selection, not only the changed paths.

## Identity, reuse and invalidation

Schema `aiseeu.discovery-checkpoint.v1` binds the full committed revision, an opaque SHA-256 of canonical repository root plus workspace configuration bytes, and the digest of the relevant discovery/model/Go scanner source and checkpoint policy. Moving the repository, changing workspace configuration or changing these rules prevents reuse. This is a local scope identity, not authenticated runtime/deployment identity.

Each successful selected per-file scanner result records kind, current path, Git blob identity, regular-committed eligibility and bounded derived evidence. Model evidence includes per-file truncation flags; persisted aggregate coverage records discovery and model limits/failures. No source text, manifest strings, unknown model IDs, alias keys or environment values are persisted. Entry checksums detect accidental corruption; they are not signatures or protection against the trusted OS owner editing/recomputing a checkpoint.

Before consulting any entry, discovery checks that the canonical repository
root, committed HEAD and workspace identity still match the loaded inventory.
A change during setup aborts the scan without reusing evidence. Discovery also
checks HEAD after scanning, and the writer checks HEAD and workspace identity
again before replacement.

Every request inventories the current committed tree and reapplies the same production-first ordering and full-scan budgets. Only matching path/blob/rules/scope entries with locally available Git objects and validated evidence are reused. Eligible added/changed blobs are scanned through the existing adapters. Deleted paths disappear; renames scan under the new path. Manifest hints are rebuilt from the current selected retained/changed manifests, so removing dependencies removes old suggestions. Go uniqueness and selection are recomputed over the current selected scope. Report references receive the current committed revision; retained file/line/blob semantics remain unchanged.

Missing, corrupt, oversized, incompatible, mis-scoped, unavailable-base or non-ancestor checkpoints fall back to the ordinary bounded full scan. An explicit `--since` that differs from the saved base also prevents reuse. Missing current blobs produce scan failure/partial coverage without stale references. A failed/oversized tree inventory reports an error rather than a whole-project conclusion. Unknown/failed files are never cached as successful evidence.

## Bounds and privacy

The scanner's existing bounds remain: 2 MiB Git tree output, 32 manifests of 64 KiB, 16 Go files with existing parser limits, 256 model files of 64 KiB, and 512 references of each model evidence class globally. Checkpoint files are capped at 4 MiB and 1,024 entries; workspace config at 8 KiB. Read output is bounded as well as metadata size. Current global ordering/budgets are reapplied even when entries are cached: reuse does not expand coverage. Dirty/untracked content, symlinks and gitlinks are never source inputs. Generated/vendor exclusions retain existing model-scanner behavior. A dependency hint is a setup suggestion, not connector activation, credentials, usage, pricing or availability.

Private directory permissions and regular-file/no-symlink/no-hardlink checks reuse the local workspace contract. On Unix the directory must exclude group/other permissions and checkpoint files must be private. The trusted machine owner remains in the threat boundary; this is not protection against concurrent hostile OS filesystem manipulation or a remote/shared multi-user cache.

## Writes, interruption and recovery

Only explicit write mode writes. A private `create_new` writer lock serializes checkpoint writers. Bytes are bounded, written to a private exclusive temporary file and `sync_all` completes before atomic same-directory rename. HEAD and workspace configuration are rechecked immediately before replacement. Any returned write error before replacement preserves previous checkpoint bytes; own temporary/lock files are removed on ordinary failure. Concurrent/stale locks cause failure rather than overwrite. Read-only reuse remains available while a lock exists.

Atomic rename is not a guarantee of power-loss durability: the parent directory is not fsynced. A process crash can leave `.aiseeu/.discovery-checkpoint.lock` and `.aiseeu/.discovery-checkpoint-PID.pending`. Recovery is an explicit owner operation: first confirm every checkpoint-writing process for this workspace has stopped; inspect the prior checkpoint and exact leftover resources; only then remove the stale lock/that process's pending file and rerun `--write-checkpoint`. The CLI never guesses that a lock is stale or deletes other processes' resources. No general cleanup/prune is required.

## Evidence boundary

The JSON `checkpoint` object exposes fallback/reuse, reused/scanned per-scanner entry counts and whether a checkpoint was written; text output includes the same summary. A Go file can have separate model and Go entries, so counts are not unique file counts. Full/incremental equivalence concerns identical bounded coverage and scanner versions, not unrestricted whole-project completeness. Static code references never establish telemetry, execution, provider entitlement or billed costs. See [the execution record](../alpha6/A6-02/implementation-report.md).

## Alpha.7 configuration evidence

[Extended discovery](EXTENDED_MODEL_DISCOVERY.md) includes the new parser and
vocabulary in the scanner rules digest. Every run reads bounded committed
configuration blobs again, recomputes cross-file alias ambiguity and validates
any explicitly requested private map. These inputs and results are excluded
from the checkpoint and its reuse counts.
