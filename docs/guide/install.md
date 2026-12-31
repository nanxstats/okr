---
icon: lucide/download
---

# Install

Install okr with Homebrew:

```console
brew install nanxstats/tap/okr
```

Or install it with Cargo:

```console
cargo install okr
```

Building from source requires Rust 1.88 or newer. To install the development
version from the main branch, run the following command:

```console
cargo install --git https://github.com/nanxstats/okr.git
```

Verify the installation:

```console
$ okr --version
okr 0.1.14
```

## Runtime tools

okr does not require R or Git at runtime for CRAN and HTTP archive sources. The
following table lists optional tools and environment variables that okr uses
when needed:

| Tool or setting | When okr uses it |
|---|---|
| `Rscript` | Optional inspection of the R version and installed packages without modifying the R library. |
| `git` | Ref resolution and clone fallback for Git sources, including private, self-hosted, and custom remotes. |
| `gh` | Optional authenticated GitHub release lookup and private archive downloads. |
| `GITHUB_TOKEN` | GitHub API authentication when an authenticated `gh` session is unavailable. |

Public forge API fallbacks let many GitHub, GitLab, Bitbucket, and Codeberg
sources work without `git`. SSH URLs and private repositories use your existing
Git or `gh` authentication without storing credentials.

Run `okr status` in an initialized project to check whether `Rscript`, `git`,
and `gh` are available.

## Configure the cache directory

By default, okr stores downloaded archives and cached Git clones by SHA-256 in
`~/.cache/okr`. To use a different directory, set `OKR_CACHE_DIR` before
running `okr`:

```console
export OKR_CACHE_DIR=/path/to/okr-cache
```
