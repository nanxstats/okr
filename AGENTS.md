# AGENTS.md

This file provides guidance for coding agents working on `okr`. `SPEC.md` is
the source of truth for behavior, schemas, grammar, naming, and milestone
scope. Read it in full before changing behavior; if this file disagrees with
`SPEC.md`, follow `SPEC.md`.

## Project boundary

okr is a Rust CLI that vendors R package sources and reference repositories
into a local source tree for coding agents.

Follow these invariants:

- okr does not install R, install packages, or write to an R library. R
  inspection is optional and does not modify the library.
- CRAN resolution is a lookup in the configured repository's `PACKAGES.gz`;
  there is no dependency or version constraint solver.
- `project.repo-url` is a complete repository URL used verbatim. Append only
  `src/contrib` paths to it, and do not infer a snapshot, date, or immutability
  from its URL. Only `project.snapshot` identifies a fixed repository.
- Runtime HTTP is synchronous. Do not add an async runtime.
- Do not add `libgit2`, `gix`, or credential storage. Run optional `git` and
  `gh` binaries through `xshell` with explicit argument vectors and inherited
  environment variables.
- `--offline` must not download files, query APIs, run `git ls-remote`, or
  clone repositories.
- Unknown `okr.toml` keys remain hard errors. Config edits performed by
  `okr add` must use `toml_edit` and preserve user comments and formatting.
- Vendor tree drift is always fatal to `verify` with exit code 4. Installed
  library drift warns by default and exits with code 4 only under `--strict` or
  `project.strict`.
- System requirement discovery and Dockerfile generation are out of scope.
  Point users to `renv::sysreqs()` or `pak::pkg_sysreqs()` and their container
  tooling instead.
- Milestone 0.2 features belong on the roadmap until that milestone starts. Do
  not partially introduce profiles, bundles, Bioconductor or local sources, PR
  refs, or transitive dependency traversal.

## Runtime architecture

The sync pipeline runs through these modules:

1. `cli` loads `config` and parses declarations through `spec`.
2. `resolve` maps CRAN versions and remote refs to pinned source plans.
3. `fetch` and `hosttools` download or clone verified artifacts; `vendor`
   extracts or clones, prunes, and atomically replaces the vendor tree.
4. `digest` hashes the resulting files; `lock` records provenance and
   integrity; `manifest` writes index and discovery files for agents.
5. `rlib` optionally compares locked package versions with the installed R
   library without modifying it.

Keep `src/main.rs` thin: parse the CLI, call the library, render any error, and
map it to its documented exit code. Put application behavior in the library
modules.

## Module map

| Module | Responsibility | Important constraints |
|---|---|---|
| `src/main.rs` | Binary entry point and `anyhow` context at the process boundary. | Keep it thin; delegate behavior to the library and preserve exit code mappings. |
| `src/lib.rs` | Public modules, shared `Error`, and stable exit code classes. | Config/spec = 2, fetch = 3, verification/coherence = 4, unexpected I/O = 1. |
| `src/cli.rs` | Clap CLI definition and orchestration for `init`, `add`, `sync`, `status`, and `verify`. | Keep `main.rs` thin; reject `--json` where unsupported; preserve sync's fast path when digests match. |
| `src/config.rs` | Strict serde models, defaults, validation, declaration normalization, and `Repository` selection. | Keep `deny_unknown_fields`, safe relative vendor paths, URL digests, and package/reference name collision checks. Keep `snapshot` and `repo-url` mutually exclusive. Never use serde to write `okr add` edits. |
| `src/spec.rs` | Parser for the supported R `Remotes` grammar and CRAN/remote disambiguation. | Preserve clear errors for milestone 0.2 and unsupported sources. Extend table-driven and hostile input tests with every grammar change. |
| `src/resolve.rs` | Repository index lookup, archive fallback, Git ref resolution, public forge API fallback, and GitHub release tiering. | Lookup only, never solve constraints. Reuse a cached index only for a snapshot; reload a `repo-url` index when online, and warn when a locked `"*"` version moved. Full 40-character SHAs skip ref resolution. Keep the `GithubReleaseApi` seam stubbable. |
| `src/resolve/dcf.rs` | Minimal DCF parser for `PACKAGES` and `DESCRIPTION`. | Support continuation lines and multiple stanzas without adding a parsing dependency. |
| `src/fetch.rs` | Synchronous HTTP and file downloads and the SHA-256 cache under `OKR_CACHE_DIR`. | Verify declared SHA-256 pins before commit, write via a temporary file and rename, reverify cache hits against their digest, index every artifact by source key for replay without an artifact digest, and fail clearly on offline misses. |
| `src/hosttools.rs` | Optional `git` and `gh` discovery and all host tool subprocess calls. | Use only `xshell` argument vectors; inherit user auth; capture tool output so it does not reach the terminal, and attach a failing tool's standard error to the error; return actionable missing tool errors; clone with `core.autocrlf=false`. |
| `src/vendor.rs` | Tar and zip extraction, clone fallback, pruning by entry kind, metadata inspection, normalized clone caching, and atomic tree replacement. | Detect archive format from leading bytes and route every format through shared wrapper and path checks; reject unsafe archive entries and special files; normalize tracked symbolic links to regular files; apply different pruning defaults for packages and references; record the actual fetch method; ensure trees rebuilt from a current prior lock reproduce their locked tree digest. |
| `src/digest.rs` | SHA-256 helpers and deterministic source tree inventories. | Sort paths, normalize separators to `/`, hash raw file bytes, and reject symlinks and nonfile entries. |
| `src/lock.rs` | Stable lock construction, serialization, and full vendor and manifest verification. | Sort entries, keep aggregate tree digests, recompute the environment digest, and keep clean rebuilds identical. Bump `LOCK_VERSION` for any schema change and keep `sync` able to regenerate older locks. |
| `src/manifest.rs` | `_manifest.json`, `_manifest.md`, `AGENTS.md` marker blocks, and managed `.gitignore` entries. | Version JSON output with `MANIFEST_SCHEMA`; bump it when an entry field is added or removed; keep package and reference sections separate; replace only text inside okr marker blocks. |
| `src/rlib.rs` | Read-only `Rscript` discovery, installed package enumeration, and coherence comparison. | Missing R is a successful skip with a note. Never run the companion install command. |
| `src/progress.rs` | Progress reporting for `sync`: live terminal region, phase summary lines, and verbose log. | Draw only on an interactive stderr, and without `--verbose` print nothing when redirected. Report each source through its own `Task`, carried by a `Fetcher` scoped to that source. Reveal a row only after the delay, reuse rows, and swap a row or header as a whole when its subject changes. Do not write to the terminal from other code while the region is live; finish the display before running R. |

## Determinism and provenance

Deterministic output is required for verification and reproducible builds.

- Use ordered collections for serialized or hashed data and sort filesystem
  inventories explicitly.
- Tree inventory records are `path<TAB>file-sha256`, joined with LF and no
  trailing newline. Paths are UTF-8 and normalized to `/`.
- The lock records no timestamp. Do not reintroduce `generated` or add another
  time field: wall clock time breaks identical rebuilds, and a placeholder
  derived from the snapshot reads like a wrong timestamp.
- Individual file hashes are internal inputs to each aggregate tree digest; do
  not serialize the file list in the lockfile or manifest. The aggregate tree
  digests are part of the environment digest.
- `tree-digest` is the only digest recorded for each entry. Do not reintroduce
  an artifact digest: each source is identified by its version and repository
  URL, its full commit SHA, or its declared `sha256` pin, and the cache indexes
  artifacts by fetch method and source for replay.
- Cloned trees are cached as normalized gzip tarballs with sorted paths, zero
  mtimes and ownership, and normalized modes.
- `fetch-method` is provenance. Rebuilds must replay the locked method through
  its own cache key instead of switching between forge archives and clones,
  whose `.gitattributes` export behavior can differ.
- Text fixtures use LF line endings enforced by `.gitattributes`; keep binary
  fixture archives unchanged.

## Tests and fixtures

- Unit tests live beside their modules. Keep the grammar tests in `spec.rs`
  exhaustive.
- CLI integration tests live in `tests/cli_project.rs` and `tests/cli_sync.rs`.
- Keep all acquisition tests local. Store reusable source inputs under
  `tests/fixtures/`; do not add tests that require live network access.
- Git tests create temporary repositories with `git init` and access them via
  `file://`. Skip a test only when it requires the optional host `git` binary.
- Lock and manifest formats are covered by `insta` snapshots under
  `src/snapshots/`. Review snapshot diffs as schema changes rather than routine
  updates.
- Tests that simulate R place a fake, read-only `Rscript` on `PATH` and assert
  warning and strict behavior separately.

## Working conventions

Before editing, check `git status` and preserve unrelated user changes. Prefer
small changes in the owning module and add regression coverage at the same
layer, followed by an end-to-end test when command behavior changes. Avoid new
dependencies; if one is necessary beyond the list in `SPEC.md` section 15,
document the reason next to it in `Cargo.toml`.

`.cargo/config.toml` sets a 7-day dependency cooldown
(`registry.global-min-publish-age`, Cargo 1.100+). Refresh `Cargo.lock` with a
plain `cargo update` and accept the versions it holds back. Bypass the cooldown
only for a fix the project needs, with
`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update <crate> --precise <version>`,
and explain why in `CHANGELOG.md`.

Run the release gates before handing off:

```console
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo publish --dry-run
```

Use conventional commits. Update `CHANGELOG.md` for user-visible changes and
keep the README roadmap limited to the milestones in `SPEC.md` section 16.
