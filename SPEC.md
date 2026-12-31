# okr design specification

okr gives coding agents readable R package sources and records which sources
they received. It builds a vendored source tree, describes that tree in
manifests for coding agents, and verifies its contents with deterministic
digests.

## 1. Make installed code readable

Installed R packages store R code in binary lazy load databases (`.rdb` and
`.rdx`) and omit compiled source files from `src/`. A coding agent inspecting
an R library can usually read `DESCRIPTION` and `NAMESPACE`, but it cannot
inspect the original implementation with plain text search.

Model evaluation environments add a second requirement: they need reproducible
source trees that can be staged before network access is disabled and checked
before an evaluation run starts. A stable digest lets the harness confirm that
every run received the same inputs and that those inputs did not change.

okr addresses both needs with a vendored tree containing the declared R
packages and reference repositories. `okr.toml` declares the desired sources,
`okr.lock` records the resolved sources and their provenance, and `okr verify`
checks the resulting files.

## 2. Keep responsibility narrow

okr vendors and verifies source context while leaving R installation, package
installation, and library management to dedicated tools:

| Task | Owner |
|---|---|
| Install R | `rig` |
| Install packages and resolve dependencies | `pak`, `renv`, `rv`, or `install.packages()` |
| Provide dated CRAN snapshots | Posit (Public) Package Manager |
| Discover system requirements | `renv::sysreqs()` or `pak::pkg_sysreqs()` |
| Construct container images | `renv` and your container tooling |
| Provide readable source context and verify it | `okr` |

When R is available, okr can inspect the installed library without modifying it
and print a companion installation command (without running it) that uses the
same repository.

## 3. Goals

1. Vendor the declared source of each R package and reference repository.
2. Accept the subset of the R `Remotes` grammar defined in §7.
3. Require the vendored package version to match the resolved version. Report
   differences between that version and the installed R library without making
   them fatal by default.
4. Record aggregate content digests that support verifying every file and
   provide one environment digest for evaluation runs.
5. Generate manifests that make the vendored tree easy for coding agents to
   discover and navigate.
6. Support offline use from a local cache in 0.1, with portable bundles planned
   for 0.2.
7. Work with any Git host supported by your `git` installation, including
   public forges, GitHub Enterprise, self-hosted GitLab, `git://` remotes, and
   SSH remotes. Reuse your existing Git and `gh` authentication instead of
   storing credentials.

## 4. Leave other jobs to other tools

- okr does not install R or R packages and does not modify an R library.
- CRAN resolution reads the configured repository's `PACKAGES` index and does
  not solve dependency constraints.
- The evaluation harness handles task definitions, agent loops, and grading;
  okr supplies JSON manifests and verification output.
- GitHub authentication comes from `gh` or `GITHUB_TOKEN`, and Git
  authentication comes from your Git configuration and environment.
- okr focuses on R package source visibility and is not designed as a general
  source vendoring tool for other languages.
- okr does not convert `renv` or `rv` lockfiles.
- System requirements and Dockerfiles describe the runtime rather than source
  context. Use `renv::sysreqs()` or `pak::pkg_sysreqs()` for system packages
  and your preferred container tooling for images. okr's container interface
  consists of `okr.lock`, the vendor tree, the manifests, `okr verify`, and
  (in 0.2) portable bundles.

## 5. Glossary

- `okr.toml`: the committed project configuration.
- `okr.lock`: the committed record of resolved versions, commits, URLs, fetch
  methods, and integrity digests.
- Vendor tree: the generated source tree (`deps-src/` by default) with one
  directory for each declared entry.
- Package: an R package vendored at one pinned version. It participates in
  source version checks and installed library diagnostics.
- Reference: any other repository included as context, such as a standards
  repository, protocol templates, or a non-R codebase. It has no package
  version checks and does not participate in R library diagnostics, though its
  commit is still pinned.
- Repository: the package repository with a CRAN layout that CRAN declarations
  resolve against—a root URL serving `src/contrib/PACKAGES.gz` and the source
  packages it lists. A configuration needs a repository if and only if it
  declares a CRAN package. It is selected by `project.snapshot` or given in
  full by `project.repo-url`.
- Snapshot: a dated PPM repository such as
  `https://packagemanager.posit.co/cran/2026-06-30`. `project.snapshot` names
  one by its date, and its contents do not change.
- Cache: the SHA-256 artifact cache under `$OKR_CACHE_DIR` (or `~/.cache/okr`
  by default).
- Manifest: `deps-src/_manifest.json` and `deps-src/_manifest.md`. Because R
  package names start with a letter, files starting with an underscore cannot
  collide with package directories.
- Profile: a curated `okr.toml` template selected by `okr init` (planned for
  0.2).
- Bundle: a deterministic archive containing `okr.toml`, `okr.lock`, the vendor
  tree, and optionally the cached artifacts needed for offline reconstruction
  (planned for 0.2).

## 6. Design a small command line

The command surface in 0.1 is:

```text
okr init [--force]
okr add <spec>... [--reference]
okr sync [--offline] [--strict]
okr status [--json]
okr verify [--json] [--strict]

Shared options: --config <path>  --quiet  --verbose
```

`--json` is available only on `status` and `verify`. Passing it to another
command returns an error.

The 0.2 roadmap adds:

```text
okr init --profile <name-or-path-or-url> [--force]
okr bundle [-o <path>] [--include-cache]
```

### `init`

`okr init` writes `okr.toml`. For the default template, it checks for a PPM
snapshot by requesting `PACKAGES.gz` for the current UTC date and walking back
at most 14 days. It writes the first available date to `project.snapshot` and
caches the response for the first sync.

Only a "not found" response advances to the preceding date; connectivity
failures and server errors return fetch errors. `okr init` does not write the
moving `latest` alias because a configuration must name a fixed snapshot.

If `Rscript` is on `PATH`, `okr init` runs it from the project directory
without modifying R state and records its `major.minor.patch` version in
`project.r-version`, omitting the field if R is absent or inspection fails.
`okr init` requires `--force` to overwrite an existing configuration and adds
the vendor path to `.gitignore` as described in §12.

In 0.2, `--profile` uses a profile template instead of the default template.

### `add`

`okr add` parses every argument with the grammar in §7 and adds it to
`[packages]`, or to `[references]` when `--reference` is passed. It edits the
file with `toml_edit` to preserve surrounding comments and formatting, without
running `sync`.

### `sync`

`okr sync` updates the generated state to match `okr.toml`. It is idempotent
and runs in five stages:

1. Resolve: map every package version and remote ref to a pinned source plan
   (§8).
2. Fetch and vendor: download or clone verified artifacts, extract them, prune
   by entry kind, and atomically replace their vendor directories (§9).
3. Lock: write `okr.lock` (§11).
4. Describe: write both manifests and, when enabled, update the managed block
   in `AGENTS.md` (§12).
5. Compare: if R is available, compare installed package versions with vendored
   versions, report any mismatches, and print the companion installation
   command. Under `--strict` or `project.strict = true`, mismatches exit with
   code 4 (§10).

When `okr.lock` matches `okr.toml` and the vendor tree matches every digest,
`okr sync` exits without rewriting files.

`okr sync` reports progress on standard error according to the terminal and
flags:

- On an interactive terminal, it draws a live region with a header naming the
  current stage and counting finished sources, one row for each active source,
  and one summary line for each finished stage. Each row shows the current step
  or a download with its bytes, rate, and host. Work that completes within a
  fraction of a second is not drawn, and a finished row is reused rather than
  removed so the region does not flicker or shift.
- With `--verbose`, it prints one summary line for each source in each stage,
  whether or not standard error is a terminal.
- When standard error is redirected without `--verbose`, it prints no progress.
- `--quiet` suppresses all progress.

Other code does not write to the terminal while the live region is active. Host
tool output is captured, and a failing tool's standard error is included in the
returned error.

### `status`

`okr status` reports the following information:

- Whether R is available and which version it exposes
- Whether that version matches `project.r-version` when declared
- Whether the configuration digest matches `okr.lock`
- Vendor tree integrity status
- Installed library coherence summary
- Cache statistics
- A copyable companion installation command

When `project.strict = true`, installed library drift makes `status` exit with
code 4. `status` does not accept a `--strict` flag.

Example companion command:

```text
install with:  Rscript -e 'pak::pkg_install(c("rpact","gsDesign"), repos="https://packagemanager.posit.co/cran/2026-06-30")'
```

### `verify`

`okr verify` hashes the full vendor tree and compares it with `okr.lock`. Tree
drift is always fatal: a clean tree exits 0 and any drift exits 4. With
`--json`, the output lists each mismatched entry along with its expected and
actual aggregate tree digests.

`--strict`, or `project.strict = true`, also makes installed library drift
fatal for evaluations that treat the installed R library as part of the checked
environment.

### `bundle` (0.2)

`okr bundle` writes a deterministic `tar.zst` containing `okr.toml`,
`okr.lock`, and the vendor tree. `--include-cache` also includes the cached
artifacts needed to rebuild that tree. Entries are sorted by path, mtimes and
ownership are zeroed, and modes are normalized to 0644 or 0755. The command
prints the bundle's SHA-256; that hash must match across machines.

### Exit codes

okr uses the following exit codes:

| Code | Meaning |
|---:|---|
| 0 | Success |
| 1 | Unexpected I/O or internal error |
| 2 | Configuration or source specification error |
| 3 | Network, resolution, or fetch error |
| 4 | Verification or strict installed library coherence failure |

## 7. Use familiar source specifications

okr supports a subset of the syntax used by the R `Remotes:` field. `okr add`
and string values in `okr.toml` accept the same grammar:

```text
spec        := [type "::"] body ["@" ref]
type        := "github" | "gitlab" | "bitbucket" | "git" | "url"
body        := owner "/" repo            (forge types; github is the default)
             | <Git URL>                 (`git::`; any protocol Git supports)
             | <HTTP(S) archive URL>     (`url::`; `.tar.gz`, `.tgz`, or `.zip`)
ref         := tag | branch | commit SHA | "*release"   (GitHub only)
```

| Specification | Meaning |
|---|---|
| `pharmaverse/admiral@v1.5.0` | GitHub tag; `github::` is implicit |
| `github::tidyverse/ggplot2` | GitHub default branch; warn and lock the resolved SHA |
| `r-lib/testthat@*release` | Latest GitHub release; resolve it and lock its SHA |
| `gitlab::jimhester/covr@abc123` | Commit or named ref on gitlab.com |
| `bitbucket::sulab/mygene.r@default` | Branch on bitbucket.org |
| `git::git@ghe.corp.example:stats/simlib.git@v2.1` | Any Git host, using your Git authentication |
| `git::https://codeberg.org/org/pkg.git@v1.0` | Explicit Git URL over HTTPS |
| `url::https://example.com/pkg_0.2.1.tar.gz` | Direct archive (`.tar.gz`, `.tgz`, or `.zip`); a `sha256` pin is required in table form |

The following `Remotes` forms are out of scope for 0.1:

| Form | Status |
|---|---|
| `bioc::...` | Planned for 0.2, using dated Bioconductor releases |
| `local::...` | Planned for 0.2, for unpublished local packages |
| `owner/repo#123` | Pull request refs are planned for 0.2 |
| `svn::...` | Not planned; use `git::` or `url::` |

Errors for these forms must name the planned milestone or the supported
alternative listed in the preceding table.

Within `[packages]`, a plain version or `"*"` means CRAN. A value containing
`/` or `::` is a remote specification. Because R package versions cannot
contain `/`, this rule is unambiguous.

## 8. Resolve and fetch sources

Resolution maps declarations to pinned versions and commits using lookups
without solving dependency constraints.

### Resolve CRAN packages

CRAN declarations resolve against one repository (§13):

- `project.snapshot = "YYYY-MM-DD"` selects the dated PPM snapshot
  `https://packagemanager.posit.co/cran/YYYY-MM-DD`.
- `project.repo-url` gives the complete root URL of any other repository with a
  CRAN layout. okr uses it verbatim, appending only `src/contrib` paths and
  inferring nothing from the URL. The repository does not need to be dated,
  follow a naming convention, or run Package Manager.

Fetch `{repository}/src/contrib/PACKAGES.gz` at most once per sync. Parse its
DCF stanzas and look up each declared package. `"*"` selects the version in the
index. An explicit version must either appear in the index or be available from
the repository's archive directory.

If the index lists the same package at multiple versions, select the highest
version using R's numeric package version ordering. Use the first URL below for
indexed versions, or the second for an explicit version not listed in the
index:

```text
{repository}/src/contrib/{name}_{version}.tar.gz
{repository}/src/contrib/Archive/{name}/{name}_{version}.tar.gz
```

Because a dated snapshot does not change, okr caches and reuses its index. A
`repo-url` may point to either a fixed snapshot or a moving repository such as
a CRAN mirror or a `latest` alias. Because okr cannot tell which, it reads the
index again on every online resolution and keeps the latest copy in the cache
for offline use.

A moving repository follows the same rules as a branch ref. `okr.lock` records
the resolved version and URL, and a later online resolution of `"*"` can pick a
newer version. When that version differs from the one in a current lock, `sync`
prints a warning and locks the new version. A fixed repository or an explicit
version keeps later resolutions on the same version.

### Resolve Git refs

A full 40-character commit SHA is already resolved. For a named ref or default
branch, run:

```text
git ls-remote <url> [<ref>]
```

This works across hosts and protocols and reuses your SSH keys and credential
helpers. If Git is unavailable or `ls-remote` fails for a GitHub, GitLab, or
Bitbucket specification, fall back to that forge's public commit API. Branch
and default branch refs produce a warning because they can move, while the lock
always records the resolved SHA.

`@*release` requires GitHub release metadata. Try these sources in order:

1. Authenticated `gh api`, reading `GH_HOST` for GitHub Enterprise.
2. The GitHub REST API with `GITHUB_TOKEN`.
3. The anonymous GitHub REST API.

If anonymous access hits a rate limit, the error suggests installing `gh` and
running `gh auth login`.

### Fetch the resolved source

Use the first applicable method that succeeds:

| Source | Method |
|---|---|
| CRAN or `url::` | Download the HTTPS archive into the cache |
| Public repository on github.com, gitlab.com, bitbucket.org, or codeberg.org | Download the forge archive at the resolved SHA into the cache |
| GitHub repository whose forge archive is unavailable | Request `repos/{owner}/{repo}/tarball/{sha}` through authenticated GitHub access |
| Other Git source, or a Git source whose archive fetch fails | Clone the locked ref with `--depth 1` and `core.autocrlf=false`, verify that `HEAD` equals the resolved SHA, and remove `.git` |

`okr.lock` records the method that succeeded. Later rebuilds must replay that
method and artifact instead of switching to another method.

The `git` executable is optional. It is required when a `git::` source needs
ref resolution or cloning, for private or self-hosted hosts without another
authenticated path, and for clone fallback. It is not needed for CRAN, `url::`,
or forge sources that resolve through an API and download as an archive.
`okr status` reports whether `git` and `gh` are available. okr does not link to
`libgit2` or `gix`.

`--offline` may reuse commits already present in `okr.lock` and artifacts in
the cache. It must not download an index or archive, query an API, run
`git ls-remote`, or clone. Missing resolution data or cached artifacts produce
a fetch error naming what must first be fetched online.

Only declared entries are vendored in 0.1. Version 0.2 may add
`transitive = "imports"`, a lookup traversal of `Imports` metadata without a
constraint solver.

## 9. Build deterministic vendor trees

Each resolved entry runs through the following pipeline:

1. Acquire: store downloaded artifacts in the SHA-256 cache, verifying any
   declared `sha256` pin before commit. Reverify cache hits against their
   digest, and commit new artifacts by writing a temporary file and renaming it
   into place. Cache a cloned source after pruning as a normalized gzip tarball
   for offline replay. Index each artifact by fetch method and source so locked
   entries replay without an artifact digest.
2. Extract safely: detect whether the archive is a gzip tarball or a zip
   archive from its leading bytes, extract it into a temporary directory, and
   strip the single wrapper directory. Reject absolute paths, `..` traversal,
   hard links, special entries, and zip compression methods other than stored
   and deflate. Write symbolic links as regular files containing their link
   target bytes rather than creating filesystem links from untrusted archives.
3. Prune by kind: apply case-insensitive default globs, then add the entry's
   `exclude` globs.
4. Replace atomically: stage `deps-src/{name}/` in a sibling temporary
   directory and rename it into place.
5. Hash the tree: inventory and hash every file left for agents. When a current
   lock from the same okr release already records this source, the rebuilt tree
   must match its `tree-digest`. A mismatch returns a fetch error reporting the
   entry because the locked source changed upstream.
6. Inspect metadata: for packages, read `Version`, `License`, and `Title` from
   `DESCRIPTION`. For references, detect a license from `LICENSE*` when present.

Package defaults exclude the following paths:

```text
data/**
pkgdown/**
docs/**
.github/**
.git*
revdep/**
**/*.rda
**/*.rds
**/*.RData
```

They also exclude `tests/**` when `include-tests = false`. Defaults keep `R/`,
`src/`, `man/`, `vignettes/`, `inst/`, `NEWS*`, `DESCRIPTION`, `NAMESPACE`,
and `LICENSE*`.

Reference defaults exclude only `.git*`. Reference repositories are not assumed
to have R package structure, so package exclusions do not apply.

The tree inventory contains one record for each regular file:

```text
relative/path<TAB>file-sha256
```

Paths are UTF-8, use `/` separators, and are sorted. Records are joined with LF
and no trailing newline. Hashing this inventory with SHA-256 produces the
entry's `tree-digest`. Symbolic links from archives and clones are written as
regular files containing their link target bytes before building this
inventory. Symlinks introduced later and other nonfile entries are rejected.

Cloned cache archives use sorted paths, zero mtimes and ownership, and
normalized modes so clean rebuilds produce identical bytes across machines.

### Preserve the fetch method

Forge archives apply `.gitattributes` rules such as `export-ignore` and
`export-subst`, while Git clones check out repository files without export
filters. As a result, the same commit can produce different trees under the two
methods. `fetch-method` is part of the lock's provenance. `okr.lock` records
the method that built the tree, and offline or bundled rebuilds replay its
cached artifact.

## 10. Separate tree integrity from library coherence

The integrity and coherence checks follow these rules:

- A vendored package's `DESCRIPTION` version must equal the version selected
  during resolution.
- `verify` exits with code 4 whenever the vendor tree differs from `okr.lock`,
  regardless of `--strict`.
- During `sync` and `status`, okr reports any declared package missing from the
  installed library or installed at a different version, shows both versions
  when available, and prints the companion installation command for the locked
  repository.
- `--strict` makes library mismatches exit with code 4 for `sync` and `verify`.
  `strict = true` under `[project]` applies the same rule to `sync`, `status`,
  and `verify` for evaluations that include the installed R library.

If R is absent, library inspection is skipped and `status` explains why no
comparison ran.

okr locates `Rscript` and runs a short script to read `installed.packages()`
under the project's `.libPaths()`, without writing to the library or running
the companion installation command.

## 11. Record provenance in `okr.lock`

`okr.lock` is generated TOML. Packages and references are stored in separate
arrays and sorted by name within each array:

```toml
version = 3
okr-version = "0.1.0"
snapshot = "2026-06-30"
config-digest = "sha256:..."
environment-digest = "sha256:..."

[[package]]
name = "rpact"
version = "4.2.1"
source = "cran"
url = "https://packagemanager.posit.co/cran/2026-06-30/src/contrib/rpact_4.2.1.tar.gz"
fetch-method = "tarball"
tree-digest = "sha256:..."
license = "LGPL-2.1"

[[package]]
name = "admiral"
version = "1.5.0"
source = "github::pharmaverse/admiral"
ref = "v1.5.0"
commit = "9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c9f2c"
fetch-method = "forge-tarball"
tree-digest = "sha256:..."
license = "Apache License (>= 2)"

[[reference]]
name = "cdisc-standards"
source = "git::git@ghe.corp.example:stds/cdisc.git"
ref = "2026-Q2"
commit = "77ab77ab77ab77ab77ab77ab77ab77ab77ab77ab"
fetch-method = "git-clone"
tree-digest = "sha256:..."
```

`version` is the lock format version. Each okr release reads and writes one
version; `sync` regenerates an older lock with a warning, and `status` and
`verify` prompt you to run `okr sync`. Version 1 also stored an
`artifact-digest` for each entry, and versions 1 and 2 included a `generated`
key.

`snapshot` appears only when the lock contains a CRAN package resolved from
`project.snapshot`. A package resolved from `project.repo-url` has no snapshot
date to record because its `url` identifies the repository.

`okr.lock` records no timestamp. Rebuilding the same sources must write the
same lock bytes, and sync time would change on every rebuild. In versions 1 and
2, `generated` held midnight of the snapshot date or the Unix epoch when no
snapshot was set. That placeholder looked like a wrong timestamp and repeated
information already in `snapshot`. Use version control history to see when the
committed lock changed.

Allowed fetch methods are `tarball`, `forge-tarball`, `gh`, and `git-clone`.
`tarball` covers direct downloads of CRAN and `url::` archives, including
`.zip` URLs, with the URL indicating the archive format.

### Use one digest convention

Serialized digest fields use a `<subject>-digest` key and an
`<algorithm>:<lowercase-hex>` value (using `sha256`). Keeping the algorithm in
the value allows changing algorithms later without renaming fields.

The `sha256` key on a direct URL declaration specifies the algorithm in its key
name because it pins the expected archive hash before download. A Git `commit`
identifies a repository revision using Git's own hash format.

### Record only the digests that have a consumer

`okr.lock` records three digests:

- `config-digest` hashes the normalized configuration model. Comments and
  formatting do not affect it. `sync` and `status` compare it with the current
  configuration to detect a stale lock.
- `environment-digest` hashes the lock format version and the sorted package
  and reference entries, including every aggregate tree digest. Evaluation
  harnesses can read it directly without running okr, and `verify` recomputes
  it to detect manual edits to `okr.lock`.
- `tree-digest` hashes the bytes agents read after extraction and pruning.
  Every package and reference has one, and it is the only digest recorded for
  each entry. `verify` recomputes it from the vendor tree, and `sync` compares
  it with trees rebuilt from locked sources. The individual file inventory in
  §9 is an input to this digest and is not serialized, keeping lockfiles and
  manifests small. Verification reports the entry whose tree changed rather
  than individual files.

`okr.lock` does not record a digest for downloaded archives. Every source has
an upstream identity: a CRAN package by its version and repository URL, a Git
source by its full commit SHA, and a direct URL by its `sha256` pin in
`okr.toml`. Hashing downloaded archives would pin bytes that Git forges do not
guarantee to keep identical across rebuilds. Such a hash can fail verification
even when every vendored file matches. The tree digest already catches every
change to the files agents read, and the cache indexes artifacts by fetch
method and source for offline replay. Go's `go.sum` makes the same choice by
hashing a module's file tree rather than its zip file, and `uv` and Cargo
record no archive hash for Git sources.

## 12. Make the vendor tree discoverable

`deps-src/_manifest.md` contains separate tables for packages and references.
Each row gives the name, version or commit, source, license, path, and single
line description (`Title` from `DESCRIPTION` when available). Its introduction
notes that the tree is generated reference material.

`deps-src/_manifest.json` contains the same information plus each entry's
`kind` and aggregate `tree_digest`. It uses `"schema": 2` as the JSON interface
for evaluation harnesses. (Schema 1 also included an `artifact_digest` field on
each entry.)

When `manifest.agents-file = true`, okr maintains this marker block in
`AGENTS.md`:

```markdown
<!-- okr:begin -->
Vendored R dependency sources and reference repos live in `deps-src/`
(see `deps-src/_manifest.md`). Read them to understand APIs and
internals. Do not edit them; they are generated by `okr sync` and
verified by hash.
<!-- okr:end -->
```

Only text between the markers may be replaced. If `AGENTS.md` does not exist,
okr creates it. This option is disabled by default so `okr sync` does not edit
a project's coding agent instructions unless enabled.

By default, okr also manages an entry for the vendor path in `.gitignore`. Set
`vendor.gitignore = false` when the repository should commit the vendor tree.
`verify` detects tree drift in both setups.

When `.Rbuildignore` exists, okr adds anchored, escaped regular expression
rules for the configured vendor path, `okr.toml`, and `okr.lock`. It does not
create `.Rbuildignore` because an okr project does not need to be an R package.

## 13. Configure the project with `okr.toml`

The following example shows the full `okr.toml` schema:

```toml
[project]
r-version = "4.5.1"                  # optional expected R; advisory only
snapshot = "2026-06-30"              # dated PPM snapshot for CRAN packages
strict = false                       # make installed library drift fatal (§10)
# repo-url = "https://ppm.example.com/cran/2026-06-30"   # instead of snapshot

[vendor]
path = "deps-src"
include-tests = true                 # tests often clarify package behavior
                                     # evaluation configs may exclude revealing tests
exclude = []                         # extra globs added to the kind defaults (§9)
gitignore = true                     # manage the vendor path in .gitignore

[manifest]
agents-file = false                  # opt in to a managed block in AGENTS.md

[packages]
rpact = "*"                          # snapshot version
gsDesign = "3.6.4"                  # explicit snapshot or archive version
admiral = "pharmaverse/admiral@v1.5.0"
covr = "gitlab::jimhester/covr@abc123"
simlib = { git = "git@ghe.corp.example:stats/simlib.git", ref = "v2.1" }
internalpkg = { url = "https://example.com/internalpkg_0.2.1.tar.gz", sha256 = "..." }
rtables = { spec = "insightsengineering/rtables@v0.6.13", exclude = ["vignettes/**"] }

[references]
cdisc-standards = "git::git@ghe.corp.example:stds/cdisc.git@2026-Q2"
protocol-templates = { git = "https://codeberg.org/org/protocols.git", ref = "main" }
bibtex-guide = { url = "https://mirrors.mit.edu/CTAN/info/bibtex/tamethebeast.zip", sha256 = "..." }
```

Validation enforces the following rules:

- A CRAN declaration in `[packages]` requires a repository configured by either
  `snapshot` or `repo-url`. Setting neither or both is a configuration error;
  when both are set, the error prints the combined `repo-url` to use instead.
- `snapshot` is the `YYYY-MM-DD` date of a PPM CRAN snapshot. Any other
  repository identifier belongs in `repo-url`.
- `repo-url` is the complete root URL of a repository with a CRAN layout (the
  value R's `repos` option takes). It must use `https://`, `http://`, or
  `file://` without whitespace, a query, a fragment, or a trailing
  `src/contrib`. Beyond these checks, okr uses it verbatim (§8).
- `r-version`, when present, is the `major.minor.patch` version expected from
  the project's `Rscript`. `sync` and `status` compare it with
  `R.version$major` plus `R.version$minor` and warn on a mismatch. `init` uses
  the current `Rscript` as a default that you can edit or remove for a
  different target runtime. okr does not infer it from CRAN's latest R release,
  and the field does not affect resolution, fetching, installation, or strict
  verification.
- String declarations use the grammar in §7. Table declarations add entry
  `spec`, `git`, `url`, `ref`, `sha256`, `exclude`, and `include-tests` keys.
- A direct URL must point to a `.tar.gz`, `.tgz`, or `.zip` archive and include
  a `sha256` pin.
- Reference declarations must use Git or URL sources (CRAN declarations under
  `[references]` fail validation).
- Package and reference names share the same vendor directory namespace and
  cannot collide.
- Branch refs are allowed with a warning because reproducibility comes from the
  resolved commit SHA.
- `vendor.path` must be a safe relative path inside the project.
- Unknown keys are hard errors (`deny_unknown_fields`). Misspelled options must
  not be ignored.

Configuration updates made by `okr add` must use `toml_edit` because
serializing the whole document through Serde would discard comments and
formatting.

## 14. Use `okr` in an evaluation

In 0.1, prepare the project and its R library while building the evaluation
image, then verify both after disabling network access:

```text
okr sync
# Install packages with your chosen tool using the repository shown by `okr status`.
# Copy the prepared project, R library, and any required cache into the image.

okr verify --strict --json || exit 1
```

Profiles and bundles make preparation portable in 0.2:

```text
okr init --profile clinical-trials   # strict=true, include-tests=false
okr sync
# Install packages with your chosen tool against the same snapshot.
okr bundle -o env.tar.zst --include-cache

# In the offline sandbox:
okr verify --strict --json || exit 1
```

okr manages source context and verification, while the evaluation harness
manages the runtime, tasks, agents, and grading.

## 15. Keep the implementation small and synchronous

### Dependencies

- `clap` with derive support
- `indicatif`
- `xshell`
- `serde`, `toml` for reads, and `toml_edit` for comment-preserving writes
- `serde_json` for manifests and JSON output
- `reqwest` 0.13 with synchronous HTTP, `default-features = false`, and
  `features = ["blocking", "json", "rustls"]`
- `flate2` and `tar`
- `zip` with `default-features = false` and `features = ["deflate-flate2"]`
  for `.zip` `url::` sources, reusing `flate2` and adding `typed-path` plus
  `nix` on macOS and the BSDs
- `sha2`
- `globset` and `walkdir`
- `tempfile`
- `anyhow` in the binary and `thiserror` in the library
- `insta` for snapshot tests
- `assert_cmd` and `predicates` as development dependencies
- `zstd` in 0.2

Keep runtime HTTP synchronous; do not add an async runtime.

### Modules

Keep `main.rs` thin: parse the command line, invoke the library, render any
error, and map it to its documented exit code. Put application behavior in
library modules:

- `config`: strict configuration parsing and validation
- `spec`: the `Remotes` grammar parser
- `resolve` and `resolve::dcf`: snapshot, metadata, and ref lookups, keeping
  GitHub release access behind the stubbable `GithubReleaseApi` seam
- `fetch`: synchronous downloads and the SHA-256 cache
- `hosttools`: `git` and `gh` discovery and subprocess calls
- `vendor`: extraction, cloning, pruning, and atomic directory replacement
- `digest`: deterministic file and tree hashes
- `lock`: stable serialization and verification
- `manifest`: Markdown and JSON manifests plus project discovery files
- `rlib`: read-only R inspection
- `cli`: command orchestration

Run `git` and `gh` through `xshell` with explicit argument vectors rather than
through a shell. Inherit the user's environment so existing authentication
works. Do not add `libgit2`, `gix`, or credential storage.

Implement the small DCF subset needed for `PACKAGES` and `DESCRIPTION` in the
crate. Support `key: value` fields, continuation lines, and multiple stanzas
without adding another parsing dependency.

### Tests

Tests must not require network access. Use synthetic package tarballs, a canned
`PACKAGES` index, and temporary repositories created with `git init` and
accessed through `file://` URLs. Skip a Git test only when it needs the
optional host `git` executable.

Keep parser tests table-driven and include hostile inputs. Cover lock and
manifest formats with reviewed `insta` snapshots. Simulate R with a fake,
read-only `Rscript` on `PATH` and test warning and strict behavior separately.

JSON output is versioned and stable. Text output may change without a schema
bump.

## 16. Milestones

### 0.1: Readable and verifiable source context

- `init`, `add`, `sync`, `status`, and `verify`
- CRAN, GitHub, GitLab, Bitbucket, `git::`, `url::`, and `@*release`
- Packages and references
- Public forge archive downloads with authenticated and clone fallbacks
- Deterministic lockfile and manifests
- SHA-256 cache and offline replay
- Installed library diagnostics and strict mode
- Release to crates.io

### 0.2: Portable evaluations and more source types

- Deterministic bundles
- Embedded profiles and `--profile <path-or-url>`
- `bioc::` and `local::`
- Pull request refs (`owner/repo#123`)
- Transitive `Imports` traversal
- License inventory report

System requirement discovery and Dockerfile generation remain out of scope per
the boundary in §4.

## 17. Resolve the remaining design questions

1. **What should happen when only some entries can be fetched?**
   Fail with exit code 3 by default, because a partial tree is easy to mistake
   for a complete one. A future `--keep-going` option could support exploratory
   diagnosis.
2. **Should transitive vendoring include `Suggests`?**
   No. Keep optional sources explicit and rely on `okr add` to opt in.
3. **Where should profiles live?**
   Start 0.2 with one or two profiles embedded in the binary, and move to a
   separate `okr-profiles` repository only when its maintenance and review
   model are clear.
