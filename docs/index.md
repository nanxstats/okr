---
icon: lucide/house
---

# okr

[![crates.io](https://img.shields.io/crates/v/okr.svg)](https://crates.io/crates/okr)
[![CI tests](https://github.com/nanxstats/okr/actions/workflows/ci.yml/badge.svg)](https://github.com/nanxstats/okr/actions/workflows/ci.yml)
[![Documentation](https://github.com/nanxstats/okr/actions/workflows/docs.yml/badge.svg)](https://nanx.me/okr/)

Reproducible R source context for coding agents.

okr downloads R package sources and reference repositories into a greppable
source tree and records provenance and digests so you can verify every file
later.

## Installed R packages and source code

An installed R library gives a coding agent little source code to read. R code
is stored in binary lazy load databases, and compiled `src/` trees are removed
during installation. Metadata files such as `DESCRIPTION` and `NAMESPACE` stay
readable, while most of the R and compiled implementation files are missing.

okr creates a synthetic monorepo alongside your project. It can hold specific
CRAN package versions, packages from Git forges, and other repositories that
contain standards, protocols, or examples. The lockfile and aggregate tree
digests support reproducible offline evaluations as well as daily agent work.

## Get started

Install okr with Homebrew:

```console
brew install nanxstats/tap/okr
```

Or install it with Cargo:

```console
cargo install okr
```

Then initialize a project:

```console
okr init
okr add ggsci
okr sync
```

These commands create the following files and directories:

- `okr.toml`: the declarations you maintain.
- `okr.lock`: the resolved versions, commits, fetch methods, and digests.
- `deps-src/`: the pruned source trees.
- `deps-src/_manifest.md` and `deps-src/_manifest.json`: indexes for people,
  agents, and evaluation harnesses.

Point coding agents to `deps-src/_manifest.md` in your task prompt when they
need vendored source context. If you want automatic discovery across sessions,
enable the optional `AGENTS.md` pointer in `okr.toml`.

Continue with the [Quick start](guide/quickstart.md) guide, or see
[Source declarations](guide/sources.md) for CRAN, GitHub, GitLab, Bitbucket,
custom Git hosts, direct tarball or zip archives, and reference repositories.

## Scope

okr does not install R, modify an R library, or solve package dependencies.
Use `rig` for R toolchains and `pak`, `renv`, `rv`, or `install.packages()` to
install packages. okr can inspect the installed library without modifying it
and report whether installed versions match the vendored sources. Handle system
requirements and container builds with those tools as well: use
`renv::sysreqs()` or `pak::pkg_sysreqs()`, then follow `renv`'s Docker workflow
to build an image. You can pass okr's lockfile, vendor tree, manifests, and
`okr verify` command directly into your container build.
