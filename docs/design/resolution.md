---
icon: lucide/network
---

# Resolution and acquisition

Resolution maps each declaration to a pinned source plan, and acquisition
downloads or clones the bytes for that plan. okr separates these two steps so
`okr.lock` records both what was selected and how its source tree was built.

## CRAN lookup

For CRAN entries, okr reads the configured repository's
`src/contrib/PACKAGES.gz` at most once per sync. A `"*"` wildcard selects the
indexed version, while an explicit version is checked against the index and
falls back to its archive URL in the same repository if superseded.

The repository is either the dated public snapshot set by `project.snapshot` or
the complete root URL set by `project.repo-url`. okr uses `repo-url` verbatim:
it appends only `src/contrib` paths and does not infer a date or layout
convention from the URL. See
[Package repository](../guide/configuration.md#package-repository) for details
on choosing between the two settings.

Because a dated `snapshot` does not change, okr reuses its cached index. A
`repo-url` repository can change over time, so okr reads its index again on
every online sync and uses the cached copy only in offline mode. If a `"*"`
entry resolves to a different version than a current lock recorded, `okr sync`
prints a warning and locks the new version, just as it does when a branch ref
moves.

When an index contains repeated records for one package with the same version,
okr accepts them. If repeated records disagree on the version, okr selects the
highest version using R's numeric package version ordering.

CRAN resolution looks up declared entries in `PACKAGES.gz` without reading
`Imports`, solving constraints, or adding undeclared packages.

## Git ref resolution

okr resolves Git refs based on the declaration form, as shown in the following
table:

| Declaration | Online resolution |
|---|---|
| Full 40-character commit | Used directly without a ref lookup. |
| Named tag, branch, or abbreviated commit | `git ls-remote`, with a public forge API fallback where available. |
| Omitted ref | Resolve the remote default branch and warn that it can move. |
| GitHub `@*release` | Resolve the latest published release through `gh`, `GITHUB_TOKEN`, or anonymous REST. |
| Offline remote | Reuse the matching commit from the prior lock. |

Regardless of the input form, `okr.lock` records the full 40-character commit
SHA. The current lock pins that commit, while a branch warning notes that a
later online resolution can move to a newer commit.

## Acquisition methods

okr picks the fastest applicable authenticated method and records the method
that succeeded as provenance in `okr.lock`:

| Source situation | Typical method |
|---|---|
| CRAN or direct URL | Verified HTTP download of a gzip tarball or zip archive |
| Public GitHub, GitLab, Bitbucket, or Codeberg repository | Forge archive at the resolved commit |
| Private GitHub repository | Authenticated `gh` archive download when available |
| Self-hosted or custom Git remote | Shallow Git clone with `core.autocrlf=false` |
| Archive download that fails | Git clone fallback |

Clone fallback verifies that `HEAD` equals the resolved commit and removes Git
metadata. okr uses your existing Git configuration, SSH keys, and credential
helpers without storing credentials.

## Cache and offline replay

HTTP downloads enter the SHA-256 cache only after their digest is verified. okr
reverifies cache hits before use and commits new files by writing a temporary
file and renaming it into place.

A cloned tree has no upstream tarball to replay. After pruning it, okr writes a
normalized gzip tarball with sorted paths, zero timestamps and ownership, and
normalized file modes. That archive is cached for later offline syncs.

Offline mode relies strictly on prior lock resolutions and verified cache hits,
without switching from an archive to a clone or contacting remote hosts.

## Safe extraction and replacement

okr detects gzip tarballs and zip archives from their leading bytes, so every
acquisition path uses one shared extraction routine and the same safety checks.
Archives must contain entries under one top-level directory. okr rejects
absolute paths, `..` traversal, hard links, and special files, and requires zip
entries to be stored or compressed with deflate. Symbolic links from archives
and clones are written as regular files containing their link target bytes. PAX
global metadata records are ignored when detecting the archive's top-level
directory.

okr prunes the extracted tree according to its entry kind, writes it through a
sibling temporary directory, and renames it into place. If a sync fails before
replacement completes, the existing vendor directory stays unchanged.
