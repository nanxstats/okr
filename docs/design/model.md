---
icon: lucide/boxes
---

# Context model

okr stores source context as a separate project artifact alongside the installed
R library rather than inside it.

## Installed R packages and source visibility

After an R package is installed, most of its implementation is no longer stored
as plain source files. R functions are packed into binary lazy load databases
(`.rdb` and `.rdx`), and compiled source files under `src/` are omitted. A
coding agent using file search can read `DESCRIPTION` and `NAMESPACE`, but it
cannot inspect the full implementation to reason about APIs and internals.

okr downloads package source archives and Git repositories and extracts their
source files into one relative directory in your project. Standard search tools
and coding agents can inspect this synthetic monorepo directly.

## Project artifacts

A synced project contains the following files and directories:

| Artifact | Role | Maintained by |
|---|---|---|
| `okr.toml` | Reviewed source declarations and policy | You, optionally through `okr add` |
| `okr.lock` | Resolved provenance and integrity digests | `okr sync` |
| `deps-src/<name>/` | Pruned source trees that agents read | `okr sync` |
| `deps-src/_manifest.md` | Markdown index for humans and agents | `okr sync` |
| `deps-src/_manifest.json` | Versioned JSON index for scripts and harnesses | `okr sync` |
| Optional `AGENTS.md` marker | Persistent discovery instructions when enabled | `okr sync` |

You can change the vendor path from `deps-src` in `okr.toml`, as long as it
remains a safe relative path inside the project.

## Sync workflow

`okr sync` builds a verified source tree from your declarations in five steps:

1. Parse and validate `okr.toml`.
2. Resolve CRAN versions and remote refs to pinned sources.
3. Download archives into the SHA-256 cache or clone repositories using your
   host tools.
4. Extract archives safely, prune files by entry kind, and atomically replace
   the vendor directory.
5. Hash the resulting files, compare them against any current lock, write
   `okr.lock` and the manifests, and inspect the installed R library without
   modifying it when `Rscript` is available.

When `okr.toml` and the vendor tree match `okr.lock`, `okr sync` verifies the
digests and exits without rewriting files. Rebuilding from the same locked
sources must produce the same normalized metadata and tree digests.

## Packages and references

Packages and references share the same fetching and verification pipeline, but
they serve different roles.

An R _package_ has a version read from `DESCRIPTION`. okr includes packages in
installed library coherence checks and prunes them with R package exclusion
rules.

A _reference_ is any other repository that provides useful context for an
agent, such as a standard, protocol, template, example corpus, or non-R
codebase. References have no package version checks and exclude only version
control metadata by default. okr locks and hashes each reference's commit or
verified archive.
