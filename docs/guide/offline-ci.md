---
icon: lucide/shield-check
---

# Offline and CI workflows

okr separates downloading from verification. Run `okr sync` online once to
populate the local cache, then rebuild or verify the same source tree without
network access.

## Warm the cache online

Set `OKR_CACHE_DIR` if you want a shared cache directory, then run `okr sync`:

```console
export OKR_CACHE_DIR=/srv/okr-cache
okr sync
```

The cache stores downloaded archives by SHA-256 and indexes them by source, so
okr replays each locked entry with its recorded fetch method. For a source
fetched by cloning, okr prunes the tree and stores a normalized tarball so it
can be replayed offline too. Cache hits are rehashed before use.

Keep `okr.toml`, `okr.lock`, and the cache together when preparing an offline
environment. The lockfile supplies the frozen commits for remote declarations,
and the cache supplies their archives.

## Rebuild without network access

Point `OKR_CACHE_DIR` at the populated cache and run `okr sync --offline`:

```console
export OKR_CACHE_DIR=/srv/okr-cache
okr sync --offline
```

Offline mode makes no network requests and does not query APIs, run
`git ls-remote`, or clone repositories. If a locked resolution or cached
artifact is missing, `okr sync --offline` exits with code 3 and reports which
source must be fetched online first.

You can delete the vendor directory before an offline sync as long as
`okr.lock` and all cached artifacts remain available. The rebuilt tree must
match every tree digest in `okr.lock`; if an entry differs, okr exits with code
3 and names that entry.

## Verify an existing tree

Run `okr verify --json` to check an existing vendor tree:

```console
okr verify --json
```

`okr verify` needs neither network access nor the artifact cache. It recomputes
each entry's aggregate tree digest, checks the generated manifests and lockfile
invariants, and exits with code 4 on any mismatch. The JSON output includes a
`schema` version number, the environment digest, and mismatches for each entry.

To also check that installed R packages match the lockfile, pass `--strict`:

```console
okr verify --strict --json
```

R inspection does not modify the library. If `Rscript` is absent, okr reports
the coherence check as skipped. When R is present, any package missing from the
library or installed at a different version fails strict verification.

## CI pattern

A CI integrity check requires one step:

```yaml
- name: Verify vendored R source context
  run: okr verify --json
```

Choose what to commit based on your environment, as shown in the following
table:

| File or directory | Recommended treatment |
|---|---|
| `okr.toml` | Commit; this is the reviewed declaration. |
| `okr.lock` | Commit; this pins provenance and digests. |
| `deps-src/` | Ignored by default; commit it when an evaluation repository must be self-contained. |
| Artifact cache | Store in the image or CI cache; do not treat it as the declaration of record. |

For an evaluation container image, run `okr sync` during the online build and
`okr verify` at offline startup:

```console
# Build stage with network access
okr sync

# Startup check without network access
okr verify --strict --json
```

## Container builds

Portable bundles are planned for milestone 0.2. Until then, carry `okr.lock`,
the vendor tree, and the cache through your own image or artifact workflow.

okr does not discover OS system packages or generate a Dockerfile. Handle OS
dependencies in your R environment tool and container build instead: use
`renv::sysreqs()` or `pak::pkg_sysreqs()` to identify system dependencies, and
follow `renv`'s Docker workflow for package restoration and image layout.

Copy `okr.lock` and the vendored source tree into your container image, then
run `okr verify` to check integrity before running your workload.
