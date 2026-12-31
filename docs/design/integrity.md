---
icon: lucide/fingerprint
---

# Integrity and reproducibility

okr verifies the pruned source trees that coding agents read. `okr.lock`
records three digests, each used for a specific check:

| Digest | Covers | Used by |
|---|---|---|
| `config-digest` | The normalized `okr.toml` model | `sync` and `status`, to detect a stale lock |
| `environment-digest` | The lock format version and every sorted entry | Evaluation harnesses and `verify` |
| `tree-digest` | The files of one vendored entry after pruning | `verify`, and `sync` when rebuilding a locked source |

## Digest naming and values

Every serialized digest field uses a `<subject>-digest` name and a prefixed
value such as `sha256:<lowercase-hex>`. The field name identifies which bytes
are hashed, and the value prefix specifies the algorithm. TOML keys use hyphens
(`environment-digest`, `tree-digest`), while JSON manifest fields use
underscores (`environment_digest`, `tree_digest`).

The `sha256` configuration key for a direct URL specifies the algorithm in its
key name because it pins the expected download hash. A Git `commit` identifies
a repository revision using Git's own hash format.

## Source identity without artifact digests

`okr.lock` does not record a separate digest for downloaded archives. Every
source has an upstream identity: a CRAN package is identified by its version
and repository URL, a Git source by its full commit SHA, and a direct `url`
source by the `sha256` pin declared in `okr.toml` (which okr checks before
storing the download in the cache).

The tree digest catches every change to the files that agents read. Hashing a
downloaded archive itself would pin archive bytes that Git forges do not
guarantee to keep identical over time. Such a hash can fail verification even
when every vendored file matches.

Offline replay does not need an archive digest either. The cache indexes each
artifact by its fetch method and source, and the locked `fetch-method` selects
which cached entry to replay.

Go makes the same choice in `go.sum` by hashing a module's file tree rather
than its zip file, and `uv` and Cargo similarly record no archive hash for Git
sources.

## Tree digest

For each vendored entry, okr recursively lists all regular files. Paths are
UTF-8, normalized to `/`, and sorted. Each record has the following form:

```text
relative/path<TAB>sha256-of-exact-file-bytes
```

okr joins the records with LF and no trailing newline, then hashes the result
with SHA-256. The resulting `tree-digest` covers every file byte exposed to the
agent. Symbolic links from archives and clones are written as regular files
containing their link target bytes before hashing. Symlinks added afterward and
other entries that are not regular files are rejected.

Only the aggregate digest is stored. Individual file hashes remain internal
inputs so lockfiles and manifests stay small as source trees grow. A
verification failure reports the changed entry and its aggregate digest rather
than individual file diffs.

When `okr sync` rebuilds an entry that a current lock from the same okr release
already records, the rebuilt tree must match the locked `tree-digest`. A
difference means the locked source changed upstream and causes a fetch error
reporting the entry. If the upstream change is expected, delete `okr.lock` and
run `okr sync` again to resolve sources fresh and record the new tree digests.

## Environment digest

`environment-digest` hashes the lock format version and the sorted package and
reference entries, including every aggregate tree digest. An evaluation harness
can record this single value for a run without running okr, and `okr verify`
recomputes it to detect manual edits to `okr.lock`.

`okr.lock` maintains the following deterministic properties:

- Packages and references are sorted by name within their section.
- No timestamp is recorded when writing the lock.
- A normalized `config-digest` detects configuration changes.
- TOML serialization is stable across runs.

Comments and formatting changes in `okr.toml` do not change `config-digest`;
changing settings or source declarations updates it.

## No timestamps in the lockfile

Syncing the same sources again writes identical `okr.lock` bytes on another
machine or in a fresh clone whose vendor tree must be rebuilt. Recording the
time of a sync would change a committed file on every rebuild. Check the
version control history of `okr.lock` to see when it changed.

## Fetch method provenance

A forge archive can apply `.gitattributes` rules such as `export-ignore` and
`export-subst`, while a Git checkout of the same commit does not apply export
filters and can produce different files. `okr.lock` records one of `tarball`,
`forge-tarball`, `gh`, or `git-clone`. `tarball` covers direct downloads of
CRAN and `url::` archives, including `.zip` URLs, with the URL itself
indicating the archive format.

Rebuilding replays the cached artifact for the locked fetch method because
switching methods on the same commit can produce different files.

## Lock format version

`okr.lock` starts with a `version` key, and each okr release reads and writes
one format version. If `okr sync` finds an older lock format, it prints a
warning and regenerates the lockfile; `okr status` and `okr verify` report the
older version and tell you to run `okr sync`.

The current lock format version is 3. Version 1 also stored an
`artifact-digest` for each entry, and versions 1 and 2 included a `generated`
key holding midnight of the snapshot date or `1970-01-01T00:00:00Z`.

## Verification checks

`okr verify` recomputes the vendor state and checks the following items:

- Lock format version and sorted entry order
- The lock's `environment-digest`
- Every package and reference `tree-digest`
- Missing or unexpected entries in the vendor directory
- Contents of the generated Markdown and JSON manifests

Any tree or manifest mismatch exits with code 4 regardless of strictness.
`okr status` reports whether `okr.toml` still matches `config-digest`, and
`okr sync` writes a new lock whenever the configuration changes. Passing
`--strict` adds an installed R library version check without modifying the
library. Missing R is reported as skipped, while a version mismatch fails
strict verification.
