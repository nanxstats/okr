# Changelog

## okr (development)

### Documentation

- Switch the documentation site to the native system font stack for text and
  Automata Mono for code, and remove the unused Source Sans 3 and JetBrains
  Mono font files.
- Revise documentation, code comments, CLI help text, and user-facing messages
  to follow the Google Developer Documentation Style Guide, remove model
  writing tics, and reduce unnecessary hyphenation (#90). Also replace
  parenthetical plurals in CLI output with singular/plural nouns and fix
  literal `\\[references\\]` escaping in `okr add --help`.

### Dependencies

- Upgrade `walkdir` from 2.5.0 to 3.1.1 (#89).

  `walkdir` 3 traverses directories through open directory handles (`openat`
  and `fstatat` on Unix, and equivalent calls on Windows) so directory
  renames or symlink swaps during a walk no longer cause
  time-of-check-to-time-of-use (TOCTOU) errors. Tree hashing and vendor
  pruning now use `walkdir::cursor::Cursor` to open files through their
  parent directory handle and read relative paths via
  `DirEntry::relative_path()`. Traversal errors preserve the underlying I/O
  error kind and cause. Vendored trees and locked tree digests are unchanged.

## okr 0.1.14

### Bug fixes

- Remove the `generated` key from `okr.lock` (#84).

  `generated` looked like the time the lock was written, but because the lock
  is deterministic it only held midnight of `project.snapshot`, or
  `1970-01-01T00:00:00Z` for a lock without a snapshot (such as one resolved
  from `project.repo-url`). The lock now records no timestamp, while the
  snapshot date remains recorded as `snapshot`.

  The lock format version is now 3. `okr sync` regenerates a version 2 lock
  with a warning, while `okr status` and `okr verify` prompt for `okr sync`.
  Because the environment digest hashes the lock format version, the
  regenerated lock and `_manifest.json` carry a new digest even when every
  locked source and tree digest is unchanged.

## okr 0.1.13

### Breaking changes

- `project.repo-url` is now the complete URL of the repository used to resolve
  CRAN packages, used exactly as written (#81). Previously, okr appended
  `project.snapshot` to it, restricting it to URLs ending in a `YYYY-MM-DD`
  date. Any repository with a CRAN layout now works regardless of URL shape: a
  Package Manager snapshot with another identifier, a Package Manager URL for a
  Linux distribution, a `latest` alias, a CRAN mirror, or a local `file://`
  repository. For example:

  ```toml
  [project]
  repo-url = "https://ppm.example.com/cran/2026-06-30+Y3JhbiwyOjQ1MjYyMTU7"
  ```

  `snapshot` and `repo-url` are now mutually exclusive. Setting both exits with
  code 2 and shows the combined `repo-url` to use instead:
  `snapshot = "2026-06-30"` with `repo-url = "https://ppm.example.com/cran"`
  becomes `repo-url = "https://ppm.example.com/cran/2026-06-30"`. The next
  `okr sync` rewrites the lock without `snapshot` and with `generated` at the
  Unix epoch. The locked URLs, tree digests, and environment digest stay the
  same.

  Configurations that set only `snapshot` are unaffected. `snapshot` still
  selects the dated Posit (Public) Package Manager CRAN snapshot, and the lock
  format is unchanged.
- Validate `repo-url` when reading the configuration (#81). It must be an
  `https://`, `http://`, or `file://` URL pointing to the repository root,
  without whitespace, a query, a fragment, or a trailing `src/contrib`.

### Improvements

- Reload the package index of a `repo-url` repository whenever an online
  `okr sync` resolves sources, because okr cannot tell whether such a
  repository is a fixed snapshot (#81). A moving repository such as a CRAN
  mirror no longer resolves against a stale cached index. The cached copy is
  still used with `--offline`, and the index of a dated `snapshot` is still
  cached.
- Warn when a `"*"` package resolves to a different version than an existing
  lock recorded after a moving repository updates between syncs (#81). The
  new version is locked, as for a branch ref.
- Read the repository for the companion installation command from the lock so
  the command keeps installing the vendored versions after `okr.toml` changes
  (#81).
- Point invalid `project.snapshot` values, such as `latest` or a snapshot
  identifier that is not a date, to `project.repo-url` (#81).

### Bug fixes

- Report a missing file behind a `file://` URL as a fetch error with exit code
  3 that names the file, instead of a bare I/O error with exit code 1 (#81).

### Dependencies

- Adopt a 7-day dependency cooldown for development with Cargo 1.100+ (#79).

### Testing

- Fix an intermittent `ETXTBSY` failure in the fake `Rscript` unit tests on
  Linux by writing the script from a child process (#79).

## okr 0.1.12

### Improvements

- Redesign the interactive `okr sync` progress display so each source reports
  its own progress (#75). A header names the stage and counts finished sources.
  The row beneath it tracks the active source and shows either the step, such
  as `resolving v1.5.0 via git ls-remote (3s)`, or a download with its bytes,
  rate, and host. Each stage ends with one summary line, such as
  `Vendored 12 sources in 14.2s · 38.4 MiB downloaded`.

  Work that finishes within 200 ms is not drawn, and a finished row is reused
  rather than removed, so a sync served from the cache no longer flashes
  messages or shifts lines.
- Print one line for each source in each stage under `--verbose`, with the
  resolved version or commit, fetch method, and download size (#75). These
  lines are also written when standard error is redirected. `--verbose` no
  longer disables the interactive display. Without `--verbose`, redirected
  output prints no progress.

### Bug fixes

- Stop `git` from writing to the terminal during `okr sync` (#75). Clones
  echoed their `$ git ...` command lines even under `--quiet`, and a failing
  `git ls-remote` printed its error before okr fell back to a forge API. Both
  overwrote the progress display and left stale lines behind. A failing `git`
  command now includes its own stderr message in the okr error.

## okr 0.1.11

### Dependencies

- Upgrade `zip` from 8.6.0 to 9.2.1 (#72). The upgrade adds `nix` as a
  transitive dependency on macOS and BSD systems.

  Archives with ASCII entry names or names flagged as UTF-8, including the
  existing fixtures, extract to identical trees and locked tree digests. `zip`
  9 improves two edge cases: unflagged names that are valid UTF-8 are now
  decoded as UTF-8 rather than CP437, and Unix mode bits in entries created on
  MS-DOS hosts are ignored in favor of DOS attributes.

## okr 0.1.10

### New features

- Accept `.zip` archives as direct `url::` sources under `[packages]` and
  `[references]` (#68). For example, a CTAN or release zip archive can now be
  declared as `{ url = "https://.../example.zip", sha256 = "..." }`. The
  archive format is detected from the downloaded bytes, and zip entries pass
  through the same wrapper directory, path safety, and symbolic link rules as
  tar entries. The `sha256` pin and the `tarball` fetch method are unchanged,
  so existing lockfiles remain valid.

### Dependencies

- Add `zip` with default features disabled and only `deflate-flate2` enabled,
  so zip decompression reuses the existing `flate2` dependency and adds
  `typed-path` as the only new transitive crate (#68).

## okr 0.1.9

### Improvements

- Keep only the digests that have a consumer in `okr.lock` (#64). The
  `artifact-digest` field on each entry is removed, leaving `config-digest`,
  `environment-digest`, and one `tree-digest` for each entry.

  Sources remain identified by snapshot and version, full commit, or a declared
  `sha256` pin. Offline replay finds cached artifacts by fetch method and
  source, and a tree rebuilt from a current lock must reproduce its locked tree
  digest.

  The lock format version is now 2 and `_manifest.json` uses schema 2 without
  `artifact_digest`. `okr sync` regenerates a version 1 lock with a warning,
  while `okr status` and `okr verify` prompt for `okr sync`.

## okr 0.1.8

### Improvements

- Stop editing `AGENTS.md` by default (#60). To enable the managed okr marker
  block, set `manifest.agents-file = true` in `okr.toml`. Existing
  configurations that already enable it keep their current behavior.

## okr 0.1.7

### Bug fixes

- Support Git repositories containing symbolic links by writing each link as a
  regular file containing its target bytes across forge archives, Git clones,
  and offline cache replay (#56).

## okr 0.1.6

### Improvements

- Explain when `@*release` cannot find a published GitHub Release, including
  how to pin a tag in a repository that publishes only Git tags, without
  printing the `gh` authentication probe or every failed API tier (#53).

## okr 0.1.5

### Improvements

- `okr init` now adds anchored, escaped rules to existing `.Rbuildignore` files
  to keep the vendored source tree, `okr.toml`, and `okr.lock` out of R package
  tarballs (#50).

### Documentation

- Document installation via Homebrew tap as an alternative to `cargo install`
  (#44).
- Remove system requirement discovery and Dockerfile generation from the
  roadmap, delegating those tasks to `renv`, `pak`, and container tooling (#43).

## okr 0.1.4

### Improvements

- Remove the default comment for `project.snapshot` from generated `okr.toml`
  and document how to select a specific dated snapshot (#40).
- Remove the unused `project.name` field from `okr.toml`. Define
  `project.r-version` as an optional exact expectation for the project's R
  runtime, validate its `major.minor.patch` format, and initialize it from the
  project's current `Rscript` when available instead of writing a placeholder
  (#39).
- Explain clearly when a synced source declared in `[packages]` has no
  `DESCRIPTION` file, including how to move or add a non-R project under
  `[references]` (#38).

## okr 0.1.3

### Improvements

- Standardize generated integrity fields on `<subject>-digest` names and
  `sha256:<hex>` values: `config-digest`, `environment-digest`,
  `artifact-digest`, and `tree-digest` in TOML, with underscore equivalents in
  JSON (#30).

### Dependencies

- Remove the unused `proptest` development dependency and disable unused
  `insta` JSON and redaction features (#32).

## okr 0.1.2

### Bug fixes

- Inspect installed packages with normal R startup semantics so customized
  system, user, and project library paths are used (#20).

### Improvements

- Initialize `project.snapshot` to the latest available dated CRAN snapshot by
  searching backward from the current UTC date, so the first bare `okr add`
  succeeds without editing `okr.toml` (#24).
- Show interactive `okr sync` progress with an overall entry counter, source
  spinners, and download bars, while keeping quiet, verbose, and redirected
  output uncluttered (#23).
- Replace serialized file hash inventories in lockfiles and JSON manifests with
  aggregate tree digests to keep generated metadata compact (#19).
- Omit environment digests from default `okr sync` output unless `--verbose` is
  set (#20).

## okr 0.1.1

### Bug fixes

- Accept repeated same-version package records in snapshot `PACKAGES` indexes,
  as emitted for R's recommended packages by Posit (Public) Package Manager
  (#11).
- Deterministically select the highest R package version when repeated snapshot
  index records disagree (#13).
- Ignore PAX global metadata headers when detecting and stripping a source
  archive's top-level directory, including archives generated by GitHub (#11).

### Dependencies

- Use full version requirements for Cargo dependencies (#10).

## okr 0.1.0

### New features

- Initial `okr` CLI with `init`, comment-preserving `add`, idempotent `sync`,
  diagnostic `status`, and integrity checking `verify` commands (#3).
- Strict `okr.toml` support for `[packages]` and `[references]`, including
  string and table entries, entry pruning options, URL SHA-256 pins, and hard
  errors for unknown keys.
- Milestone 0.1 R `Remotes` grammar: CRAN snapshot entries, GitHub, GitLab,
  Bitbucket, arbitrary `git::` sources, verified `url::` tarballs, named refs,
  full commit pins, and GitHub `@*release` resolution.
- Clear deferral errors for Bioconductor and local sources (milestone 0.2),
  pull request refs (milestone 0.3), and unsupported SVN sources.
- CRAN resolution by lookup in dated `PACKAGES.gz` metadata without a
  dependency solver, including explicit version pin validation and CRAN archive
  fallback URLs.
- Tiered GitHub access through authenticated `gh`, `GITHUB_TOKEN`, and
  anonymous REST, with public forge archive downloads and shallow Git clone
  fallback using existing credentials.
- SHA-256 artifact cache with verified hits, atomic writes, normalized cloned
  tree archives, `OKR_CACHE_DIR`, and full `--offline` rebuild support.
- Deterministic package and reference vendoring with safe tar extraction,
  top-level directory stripping, pruning by entry kind, user exclude globs,
  `core.autocrlf=false` clones, and atomic vendor directory replacement.
- Stable `okr.lock` generation with config hashes, file inventories, tree
  digests, artifact hashes, fetch method provenance, and a reproducible
  environment digest.
- Full vendor tree and generated manifest verification, including versioned
  JSON mismatch reports and exit code 4 on any integrity drift.
- Versioned `_manifest.json`, separate package and reference tables in
  `_manifest.md`, managed marker blocks in `AGENTS.md`, and idempotent
  `.gitignore` updates.
- Read-only installed R library inspection: missing R is skipped, while version
  mismatches warn by default and fail under `--strict` or `project.strict`,
  printing (without running) a companion installation command.
- Deterministic local fixtures and test coverage for offline rebuilds, no-op
  syncs, local `file://` Git remotes, deliberate tree mutation, strict
  coherence, and identical lock and manifest regeneration without network
  access.
