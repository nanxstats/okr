---
icon: lucide/package-open
---

# Quick start

Run these commands from the root of an existing R project.

## Initialize the project

Create `okr.toml` with `okr init`:

```console
okr init
```

`okr init` searches backward from the current UTC date for the latest available
dated Posit (Public) Package Manager CRAN snapshot. It writes that date to
`okr.toml` and caches the package index for the first sync. It also adds
`/deps-src/` to `.gitignore`. If `.Rbuildignore` already exists, `okr init`
adds anchored rules for the vendor path, `okr.toml`, and `okr.lock` so R
excludes them from package tarballs. If `Rscript` is available, `okr init`
records the detected R version in `project.r-version` as an advisory setting;
otherwise, it omits the field. Pass `--force` to overwrite an existing
`okr.toml` file.

## Declare sources

Add a CRAN package and a package hosted on GitHub:

```console
okr add ggsci
okr add pharmaverse/admiral@v1.5.0
```

Bare package names become `"*"` entries under `[packages]`, resolved from the
configured snapshot or [package repository](configuration.md#package-repository).
Remote specifications use R's `Remotes` syntax. `okr add` updates `okr.toml`
without running a sync and preserves existing comments and formatting.

To include a repository that is not an R package as background material for the
agent, add it as a reference:

```console
okr add --reference git::https://codeberg.org/org/protocols.git@main
```

okr vendors the entries you declare without traversing package dependencies.

## Build the source context

Run `okr sync` to resolve package versions and commit SHAs, download verified
archives, prune and write the source trees, and generate the lockfile and
manifests:

```console
okr sync
```

The command produces the following layout:

```text
okr.toml
okr.lock
deps-src/
├── _manifest.json
├── _manifest.md
├── admiral/
├── ggsci/
└── protocols/
```

When you ask a coding agent to use the vendored context, point it to
`deps-src/_manifest.md` and tell it not to edit files in `deps-src/`. To keep
that pointer in `AGENTS.md`, set `manifest.agents-file = true` in `okr.toml`.
This option is disabled by default. Rerunning `okr sync` when the configuration
and vendor tree are unchanged verifies the digests and exits without rewriting
files.

## Inspect and verify

Inspect project status and verify tree integrity with the following commands:

```console
okr status
okr verify
```

`okr status` reports lock freshness, vendor tree integrity, host tool
availability, cache usage, and installed library coherence when R is available.
It also prints a companion package install command for the locked repository
without running it.

`okr verify` hashes the vendored tree and generated manifests and exits with
code 4 if anything has changed. To also check that installed R package versions
match the lockfile, pass `--strict`:

```console
okr verify --strict --json
```

The JSON output includes a `schema` version field for CI and evaluation
harnesses.
