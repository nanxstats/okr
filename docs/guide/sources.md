---
icon: lucide/git-fork
---

# Source declarations

okr supports CRAN packages and a subset of R's `Remotes` syntax. It does not
traverse package dependencies, so you must declare every package or reference
repository you want in the vendor tree.

## CRAN packages

Under `[packages]`, `"*"` selects the package version listed in the configured
repository index. An explicit version pins that version; if it is no longer in
the index, okr uses the archive URL in that repository.

```toml
[project]
snapshot = "2026-06-30"

[packages]
rpact = "*"
gsDesign = "3.6.4"
```

`okr add rpact` writes the `"*"` form. okr resolves CRAN packages by looking
them up in `PACKAGES.gz` and does not solve dependencies or version
constraints.

`snapshot` selects a dated Posit (Public) Package Manager CRAN snapshot. To
resolve CRAN packages from any other repository, set `repo-url` to its complete
URL instead. For details, see
[Package repository](configuration.md#package-repository).

## Remote grammar

Remote declarations follow this grammar:

```text
[type::]body[@ref]
```

The following table lists the supported remote types:

| Type | Body | Example |
|---|---|---|
| GitHub (implicit) | `owner/repo` | `pharmaverse/admiral@v1.5.0` |
| `github::` | `owner/repo` | `github::tidyverse/ggplot2@main` |
| `gitlab::` | `owner/repo` | `gitlab::jimhester/covr@abc123` |
| `bitbucket::` | `owner/repo` | `bitbucket::sulab/mygene.r@default` |
| `git::` | Any URL understood by Git | `git::git@ghe.example:stats/simlib.git@v2.1` |
| `url::` | HTTP or HTTPS `.tar.gz`, `.tgz`, or `.zip` URL | Requires table form with `sha256` (see Direct archives). |

A ref can be a branch, a tag, an abbreviated commit, or a full 40-character
commit SHA. okr resolves named refs and records the resolved commit SHA in
`okr.lock`. Branches and omitted refs produce a warning because their target
can move on a later online sync, though the lockfile pins the resolved commit.
A full 40-character commit skips remote ref resolution.

GitHub sources also support `@*release`:

```console
okr add r-lib/testthat@\*release
```

okr resolves the latest release tag through authenticated `gh`, `GITHUB_TOKEN`,
or anonymous GitHub API access, then records its commit in `okr.lock`.

`@*release` selects the latest published GitHub Release, not the newest Git
tag. For a repository that publishes tags without releases, pin the tag
directly, such as `owner/repo@v1.2.3`.

## Custom Git hosts

Use `git::` for GitHub Enterprise, self-hosted GitLab, Codeberg, SSH remotes,
or any other transport supported by your `git` executable:

```toml
[packages]
simlib = { git = "git@ghe.example:stats/simlib.git", ref = "v2.1" }

[references]
protocols = "git::https://codeberg.org/org/protocols.git@main"
```

okr runs `git` with explicit arguments, inheriting your SSH configuration and
credential helpers without prompting for or storing credentials.

## Direct archives

A direct URL must point to a `.tar.gz`, `.tgz`, or `.zip` archive and use table
form with the expected SHA-256 of the downloaded file:

```toml
[packages]
internalpkg = {
  url = "https://example.com/internalpkg_0.2.1.tar.gz",
  sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
}

[references]
tamethebeast = {
  url = "https://mirrors.mit.edu/CTAN/info/bibtex/tamethebeast.zip",
  sha256 = "4bbdb2d35190426f15d508723600c07e883c67e40fd9f857783c93f3b5130428",
}
```

Compute the pin from a downloaded copy with `shasum -a 256` or `sha256sum`. okr
verifies this digest before storing the file in the cache.

okr detects the archive format from the downloaded bytes (not the URL
extension) and applies the same extraction rules to gzip tarballs and zip
archives. Each archive must contain one top-level directory that okr strips
during extraction. okr converts symbolic links into regular files containing
the link target bytes, and rejects hard links, special files, absolute paths,
and path traversal. Zip entries must use stored or deflate compression (the
default for standard tools, forges, and mirrors).

`okr.lock` records a direct download as `fetch-method = "tarball"` for both tar
and zip archives. The declared URL and `sha256` pin identify the source.

## Packages and references

`[packages]` and `[references]` follow different version and pruning rules, as
shown in the following table:

| Kind | Purpose | Version semantics | Default pruning |
|---|---|---|---|
| `[packages]` | R package implementation context | Package version plus optional commit | Excludes R data and build artifacts |
| `[references]` | Standards, protocols, examples, or other repositories | Pinned commit or verified archive (no R package version) | Excludes version control metadata only |

Entries under `[references]` cannot use CRAN version strings such as `"*"` or
`"1.2.3"`. To add a Git reference from the command line, run
`okr add --reference <spec>`.

## Pruning

By default, package vendoring excludes the following paths using
case-insensitive glob matching:

- `data/**`, `pkgdown/**`, `docs/**`, `.github/**`, and `revdep/**`
- Git metadata matched by `.git*`
- Serialized R data files such as `*.rda`, `*.rds`, and `*.RData`
- `tests/**` when `include-tests = false`

Source and documentation files remain, including `R/`, `src/`, `man/`,
`vignettes/`, `inst/`, `NEWS*`, `DESCRIPTION`, `NAMESPACE`, and licenses.
Reference repositories exclude only `.git*` by default so non-R documentation,
data, and tooling are preserved.

okr adds global `vendor.exclude` patterns and entry `exclude` patterns on top
of these defaults. Because pruning changes the tree digest, run `okr sync`
after editing any exclusion pattern.

## Unsupported and planned source forms

The following `Remotes` forms are not supported in milestone 0.1:

| Form | Status |
|---|---|
| `bioc::...` | Planned for milestone 0.2. |
| `local::...` | Planned for milestone 0.2. |
| `owner/repo#123` | Pull request refs are planned for milestone 0.2. |
| `svn::...` | Not planned; use `git::` or a verified `url::` archive. |

Profiles, portable bundles, and transitive dependency traversal are also
planned for milestone 0.2.
