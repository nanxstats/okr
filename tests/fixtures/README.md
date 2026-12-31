# Test fixtures

These fixtures are synthetic and require no network access.

- `fixture-repo/2026-06-30`: root of a repository with a CRAN `src/contrib`
  layout.
- `forge`: archive fixture whose top-level directory name includes a commit
  hash.
- `zip`: Info-ZIP archive of a reference tree (not an R package) with directory
  entries and both stored and deflated members, built from `zip/source` with
  `zip -X -r ../reference-archive.zip notes-1.0`.
- `reference-repo`: Git fixture (not an R package) whose `.gitattributes` file
  exercises the documented `export-ignore` fetch method caveat.
