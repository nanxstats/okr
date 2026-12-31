---
icon: lucide/terminal
---

# CLI reference

Run `okr --help` or `okr <COMMAND> --help` to view the help text bundled with
your installed version:

```text
okr [GLOBAL OPTIONS] <COMMAND>
```

## Global options

The following options apply to all subcommands:

| Option | Meaning |
|---|---|
| `--config <PATH>` | Configuration path; defaults to `okr.toml`. The file's parent is the project directory. |
| `--quiet` | Suppress informational output. Conflicts with `--verbose`. |
| `--verbose` | Print additional sync diagnostics: one line for each source in each stage, the environment digest, and the cache summary. |
| `--json` | Output versioned JSON for `status` or `verify`. Returns an error for other commands. |
| `-h`, `--help` | Show help. |
| `-V`, `--version` | Show the installed version. |

## Commands

### `okr init [--force]`

Creates a default `okr.toml` configuration and manages its `.gitignore` entry.
If `.Rbuildignore` already exists, `okr init` also adds anchored rules for the
vendor path, `okr.toml`, and `okr.lock`. It checks the current UTC date and up
to 13 preceding dates for the first available snapshot, caching the
`PACKAGES.gz` response. When `Rscript` is available on `PATH`, `okr init` records its version in
`project.r-version`. Because R is optional, it omits the field if `Rscript` is
absent or detection fails.

Pass `--force` to replace an existing `okr.toml` file. The `--profile` option
is reserved for milestone 0.2 and returns an error explaining that profiles are
not available yet.

### `okr add <SPEC>... [--reference]`

Adds one or more source declarations to `okr.toml` without running a sync. Bare
names are CRAN packages; remote forms follow the grammar in
[Source declarations](sources.md). Pass `--reference` to write to `[references]`
instead of `[packages]`.

`okr add` does not overwrite existing entries, and it preserves TOML comments
and formatting. Direct URL sources (`.tar.gz`, `.tgz`, or `.zip` archives)
require a `sha256` pin, so write them in table form in `okr.toml`.

### `okr sync [--offline] [--strict]`

Updates the project to match `okr.toml` in five stages: resolve sources,
download archives or clone repositories, prune and write the vendor tree, write
the lockfile and manifests, and check the installed R library. `--offline`
disables network requests and Git clones, requiring prior lock resolutions and
cached artifacts. `--strict` makes installed library mismatches exit with code
4.

When `okr.toml` and the vendor tree match `okr.lock`, `okr sync` verifies the
digests and exits without rewriting files. When the lock is current and okr
rebuilds an entry, the rebuilt tree must match the locked tree digest. If
`okr.lock` uses an older lock format, `okr sync` prints a warning and
regenerates it.

On an interactive terminal, `okr sync` draws live progress on standard error:

```text
Resolved 12 sources in 1.4s
⠹ Vendoring sources 4/12
    admiral  ━━━━━━━╸────────   1.9/4.1 MiB  412.5 KiB/s  from github.com
```

The header shows the stage and counts finished sources. The row beneath it
shows the active source: either a step such as
`resolving v1.5.0 via git ls-remote (3s)`, or a download with its bytes, rate,
and host. Work that finishes within a fraction of a second, such as a cache
hit, is not drawn, so a cached sync shows only its results. Each stage leaves
one summary line when it ends.

`--verbose` prints one line for every source, for example
`✓ admiral  vendored 1.5.0 (forge-tarball) · downloaded 4.1 MiB in 9.8s`, even
when standard error is redirected. Without `--verbose`, redirected output
prints no progress, and `--quiet` suppresses progress everywhere.

### `okr status [--json]`

`okr status` prints the following information:

- R availability and version, plus whether it matches `project.r-version` when
  configured
- `git` and `gh` availability
- Lockfile presence and whether it matches `okr.toml`
- Vendor tree status and mismatch count
- Installed library coherence
- Cache path, artifact count, and total size
- A ready-to-run package installation command when packages are locked

`okr status` does not run the installation command. When `project.strict = true`,
an installed library mismatch exits with code 4.

### `okr verify [--json] [--strict]`

Rehashes the full vendored tree and generated manifests against `okr.lock`. Any
tree or manifest mismatch exits with code 4. Passing `--strict`, or setting
`project.strict = true`, also checks the installed R library and fails on
version mismatches.

The JSON output contains `schema`, `ok`, `environment_digest`, `mismatches`,
and optional `coherence` fields. Without `--json`, `okr verify` prints the
environment digest on success.

## Exit codes

okr uses the following exit codes:

| Code | Class |
|---:|---|
| `0` | Success. |
| `1` | Unexpected I/O or internal error. |
| `2` | Configuration or source specification error. |
| `3` | Network, fetch, or offline cache miss error. |
| `4` | Integrity verification or strict installed library coherence failure. |
