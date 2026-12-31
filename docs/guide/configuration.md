---
icon: lucide/settings-2
---

# Configuration

`okr.toml` declares the source context for one project and is meant to be
reviewed and committed. okr resolves all paths relative to the directory that
contains `okr.toml`, including when you pass `--config` to select a file outside
the current directory.

Unknown keys cause an error at every level so misspelled settings fail
immediately.

## Complete example

The following example shows the available sections and entry formats in
`okr.toml`:

```toml
[project]
r-version = "4.5.1" # optional expected project runtime
snapshot = "2026-06-30"
strict = false
# repo-url = "https://ppm.example.com/cran/2026-06-30" # instead of snapshot

[vendor]
path = "deps-src"
include-tests = true
exclude = []
gitignore = true

[manifest]
agents-file = false

[packages]
rpact = "*"
gsDesign = "3.6.4"
admiral = "pharmaverse/admiral@v1.5.0"
simlib = { git = "git@ghe.example:stats/simlib.git", ref = "v2.1" }
internalpkg = { url = "https://example.com/internalpkg_0.2.1.tar.gz", sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }
rtables = { spec = "insightsengineering/rtables@v0.6.13", exclude = ["vignettes/**"] }

[references]
cdisc-standards = "git::git@ghe.example:stds/cdisc.git@2026-Q2"
protocol-templates = { git = "https://codeberg.org/org/protocols.git", ref = "main" }
tamethebeast = { url = "https://mirrors.mit.edu/CTAN/info/bibtex/tamethebeast.zip", sha256 = "4bbdb2d35190426f15d508723600c07e883c67e40fd9f857783c93f3b5130428" }
```

## Project settings

The `[project]` table accepts the following keys:

| Key | Default | Meaning |
|---|---|---|
| `r-version` | unset | Expected R runtime version for the project harness (advisory only). |
| `snapshot` | unset | `YYYY-MM-DD` date of the Posit (Public) Package Manager CRAN snapshot used to resolve CRAN packages. |
| `strict` | `false` | Make installed library version mismatches fail `sync`, `status`, and `verify` with exit code 4. |
| `repo-url` | unset | Complete root URL of any other repository with a CRAN layout, used verbatim. Cannot be combined with `snapshot`. |

`r-version` uses R's `major.minor.patch` format, such as `4.5.1`. When you set
it, `okr sync` and `okr status` compare it with the version reported by
`Rscript` on `PATH` and warn if they differ. This setting is advisory: okr
records it for your project or evaluation harness without selecting,
installing, or strictly verifying R, and without affecting package resolution.

`okr init` runs `Rscript` from `PATH` in the project directory without
modifying R state and records its version if detection succeeds. If R is absent
or unavailable, initialization succeeds and omits the optional field. Edit or
remove the generated value if your target harness uses a different R version
(okr never substitutes CRAN's latest stable R release because that may not
match your runtime).

## Package repository

okr resolves CRAN packages from one repository. If your configuration declares
a CRAN package, select a repository with either `snapshot` or `repo-url`. A
configuration with only remote sources can omit both.

### Dated public snapshot

`snapshot` is shorthand for the public Posit Package Manager CRAN archive.
Setting `snapshot = "2026-06-30"` resolves packages from
`https://packagemanager.posit.co/cran/2026-06-30`.

`okr init` sets `snapshot` to the latest available date found within a 14-day
search window and does not write a moving `latest` alias. This date determines
which versions `"*"` CRAN declarations resolve to. To target a specific
snapshot, replace the generated date with your chosen `YYYY-MM-DD` date and run
`okr sync` again so okr refreshes the lockfile and vendored sources.

### Any other repository

Use `repo-url` for a repository other than a dated public snapshot: a
self-hosted Package Manager, an internal repository with a CRAN layout, a CRAN
mirror, or a local filesystem repository. Set `repo-url` to the complete
repository root URL (the value R's `repos` option accepts) and remove
`snapshot`:

```toml
[project]
repo-url = "https://ppm.example.com/cran/2026-06-30+Y3JhbiwyOjQ1MjYyMTU7"
```

okr uses the URL verbatim. It reads `<repo-url>/src/contrib/PACKAGES.gz` and
the package archives under `<repo-url>/src/contrib/`, without inferring a date
or layout convention from the URL. The following table shows valid `repo-url`
values:

| Repository | `repo-url` |
|---|---|
| Package Manager snapshot with any identifier | `https://ppm.example.com/cran/2026-06-30+Y3JhbiwyOjQ1MjYyMTU7` |
| Package Manager URL for a Linux distribution | `https://packagemanager.posit.co/cran/__linux__/noble/2026-06-30` |
| Moving alias | `https://ppm.example.com/internal/latest` |
| CRAN mirror | `https://cloud.r-project.org` |
| Local repository | `file:///srv/cran-mirror` |

The URL must use `https://`, `http://`, or `file://`, point to the repository
root rather than `src/contrib`, and contain no whitespace, query, or fragment.

You cannot set both `snapshot` and `repo-url`, because okr does not append the
snapshot date to `repo-url`. If a configuration sets both, okr returns an error
showing the combined `repo-url` to use. For example, write
`repo-url = "https://ppm.example.com/cran/2026-06-30"` rather than setting
`snapshot = "2026-06-30"` alongside `repo-url = "https://ppm.example.com/cran"`.

### Fixed and moving repositories

Because a dated `snapshot` does not change, okr caches its package index and
reuses it.

okr cannot tell whether a `repo-url` points to a fixed snapshot or a moving
repository such as a CRAN mirror or a `latest` alias. It reads the index again
on every online sync that resolves sources, and keeps the latest copy in the
cache for `--offline`. For a fixed repository, this produces the same result.

For a moving repository, `"*"` resolves to the version listed in the index at
that time. `okr.lock` records the resolved version, URL, and tree digest, and
`okr verify` checks them. A later sync that resolves again, such as after a
configuration change or in a fresh checkout without the vendor tree, can select
a newer version. If it replaces a version recorded in a current lockfile,
`okr sync` prints a warning and locks the new version. To keep later syncs on
the same versions, point `repo-url` at a fixed snapshot, declare explicit
versions, or rebuild from the cache with `okr sync --offline`.

## Vendor settings

The `[vendor]` table accepts the following keys:

| Key | Default | Meaning |
|---|---|---|
| `path` | `"deps-src"` | Normalized relative destination directory inside the project. Absolute paths and `..` are rejected. |
| `include-tests` | `true` | Keep package test suites unless an entry overrides this setting. |
| `exclude` | `[]` | Additional case-insensitive glob patterns applied to every entry. |
| `gitignore` | `true` | Manage a root-relative entry for the vendor directory in `.gitignore`. |

By default, okr applies R package pruning rules to packages before adding your
`exclude` patterns, while reference repositories exclude only version control
metadata. For details, see [Pruning](sources.md#pruning).

Set `gitignore = false` if you want to commit the vendored sources, such as in
a self-contained benchmark repository. If `okr init` already added
`/deps-src/` to `.gitignore`, remove that line manually; setting
`gitignore = false` stops future edits without deleting existing lines.
`okr verify` detects tree drift whether or not you commit the vendor directory.

## Manifest settings

The `[manifest]` table accepts the following key:

| Key | Default | Meaning |
|---|---|---|
| `agents-file` | `false` | Manage a pointer to the source manifest in `AGENTS.md`. |

By default, okr does not edit `AGENTS.md`. Set `agents-file = true` to maintain
an okr marker block in that file. okr replaces only the text between
`<!-- okr:begin -->` and `<!-- okr:end -->` and preserves all other content.

Setting `agents-file = false` disables future updates without removing an
existing block. Delete the block manually if you no longer want it.

## Entry values

`[packages]` and `[references]` map a safe directory name to either a string or
a table. Entry names may contain ASCII letters, digits, `.`, `_`, and `-`, and
package names must start with a letter. A name cannot appear in both sections.

The table form accepts one of `spec`, `git`, or `url` (an HTTP or HTTPS
`.tar.gz`, `.tgz`, or `.zip` archive), along with the following optional keys:

| Key | Meaning |
|---|---|
| `ref` | Branch, tag, or commit, when not already specified in `spec`. |
| `sha256` | Required 64-character SHA-256 of the downloaded archive for `url` sources; invalid for other sources. |
| `exclude` | Extra case-insensitive globs for this entry. |
| `include-tests` | Override of `vendor.include-tests` for this package. |

For all supported string forms and examples, see
[Source declarations](sources.md).

## Edit configuration with okr add

`okr add` edits `okr.toml` while preserving comments and formatting. It creates
`[packages]` or `[references]` if missing, and exits with an error if the entry
already exists. For options available only in table form, such as a direct URL
SHA-256 pin or entry exclusion rules, edit `okr.toml` directly.

After changing any declaration or exclusion rule, run `okr sync` to update the
lockfile and vendor tree.
