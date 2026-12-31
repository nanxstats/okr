# okr

[![crates.io](https://img.shields.io/crates/v/okr.svg)](https://crates.io/crates/okr)
[![CI tests](https://github.com/nanxstats/okr/actions/workflows/ci.yml/badge.svg)](https://github.com/nanxstats/okr/actions/workflows/ci.yml)
[![Documentation](https://github.com/nanxstats/okr/actions/workflows/docs.yml/badge.svg)](https://nanx.me/okr/)

Reproducible R source context for coding agents.

Installed R packages give coding agents little source code to inspect. R code is
packed into binary lazy load databases (`.rdb` and `.rdx`), and compiled `src/`
trees are removed at installation time. okr vendors package source trees into a
greppable synthetic monorepo and records integrity digests for verification.

## Install

Install okr with Homebrew:

```console
brew install nanxstats/tap/okr
```

Or install it with Cargo:

```console
cargo install okr
```

## Quickstart

```console
okr init
okr add ggsci
okr sync
# Point your coding agent at deps-src/
```

`okr init` finds the latest available dated CRAN snapshot and writes its date
to `okr.toml`, so you can add bare CRAN package names right away. It searches
backward from the current UTC date and caches the package index for the first
sync.

`okr sync` writes `okr.lock`, `deps-src/_manifest.json`, and
`deps-src/_manifest.md`. Running it again when the configuration and vendor
tree are unchanged does nothing. By default, okr does not edit `AGENTS.md`. To
add a managed pointer to the source manifest, set `manifest.agents-file = true`
in `okr.toml`.

## Evaluation workflow

Build the source context online, then run `okr verify` in an evaluation
sandbox:

```console
okr sync
okr verify --strict --json
```

`okr verify` exits with code 4 if any vendored file or generated manifest
differs from `okr.lock`. Passing `--strict` also checks that installed R
package versions match the lockfile when R is available, without modifying the
R library. To rebuild the vendor tree from the local cache without network access, run
`okr sync --offline`. The lockfile records one aggregate
digest for each pruned source tree. `okr verify` recomputes that digest from
every vendored file, and rebuilding from a locked source must produce the same
digest.

## Git and GitHub authentication

For GitHub API requests, okr uses the `gh` CLI when installed and
authenticated, falls back to `GITHUB_TOKEN`, and otherwise uses anonymous
access with lower rate limits. Private GitHub repositories try the same order
before falling back to `git`. GitHub Enterprise, self-hosted GitLab, Codeberg,
SSH URLs, and other `git::` remotes use your existing Git credential helpers
and SSH configuration without storing credentials.

## Scope

okr handles source trees, manifests, and verification without installing R,
installing packages, discovering OS dependencies, or generating Dockerfiles.
Use `rig`, `pak`, `renv`, or `rv` to install R and packages, `renv::sysreqs()`
or `pak::pkg_sysreqs()` for system requirements, and `renv`'s Docker workflow
to build container images.

## License

MIT
