//! Deterministic file and source tree SHA-256 digests.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Component, Path};

use sha2::{Digest, Sha256};
use walkdir::cursor::Cursor;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDigest {
    /// Prefixed digest (`sha256:...`) for lockfile storage.
    pub digest: String,
    /// Relative paths with `/` separators mapped to lowercase hex file SHA-256 digests.
    pub files: BTreeMap<String, String>,
}

/// Computes the lowercase hexadecimal SHA-256 digest of `bytes`.
#[must_use]
pub fn sha256_bytes(bytes: impl AsRef<[u8]>) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes.as_ref());
    encode_hex(hasher.finalize().as_slice())
}

/// Computes the SHA-256 digest of a file by streaming it in chunks.
pub fn sha256_file(path: &Path) -> Result<String> {
    sha256_reader(File::open(path)?)
}

fn sha256_reader(reader: impl Read) -> Result<String> {
    let mut reader = BufReader::new(reader);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(encode_hex(hasher.finalize().as_slice()))
}

/// Computes the aggregate SHA-256 digest of a directory's regular files.
///
/// Encodes each entry as `path<TAB>digest` sorted by path and joined with LF
/// (no trailing newline), using `/` separators regardless of host OS.
pub fn tree_digest(root: &Path) -> Result<TreeDigest> {
    let mut files = BTreeMap::new();
    let mut cursor = Cursor::builder()
        .min_depth(1)
        .follow_links(false)
        .build(root);
    while let Some(entry) = cursor.next() {
        let entry = entry.map_err(walk_error)?;
        let dir_entry = entry.dir_entry();
        if dir_entry.file_type().is_dir() {
            continue;
        }
        if !dir_entry.file_type().is_file() {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "source tree contains unsupported entry (not a regular file): {}",
                    dir_entry.path().display()
                ),
            )));
        }
        let normalized = normalize_relative_path(dir_entry.relative_path())?;
        let file = match entry.parent() {
            Some(parent) => parent.open_file(dir_entry.file_name())?,
            None => File::open(dir_entry.path())?,
        };
        let file_digest = sha256_reader(file)?;
        files.insert(normalized, file_digest);
    }

    let mut inventory = String::new();
    for (index, (path, digest)) in files.iter().enumerate() {
        if index != 0 {
            inventory.push('\n');
        }
        inventory.push_str(path);
        inventory.push('\t');
        inventory.push_str(digest);
    }

    Ok(TreeDigest {
        digest: format!("sha256:{}", sha256_bytes(inventory)),
        files,
    })
}

fn normalize_relative_path(path: &Path) -> Result<String> {
    let mut normalized = String::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "tree path is not relative and normalized: {}",
                    path.display()
                ),
            )));
        };
        let part = part.to_str().ok_or_else(|| {
            Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("tree path is not valid UTF-8: {}", path.display()),
            ))
        })?;
        if part.contains(['\n', '\r', '\t']) {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("tree path contains a control separator: {}", path.display()),
            )));
        }
        if !normalized.is_empty() {
            normalized.push('/');
        }
        normalized.push_str(part);
    }
    if normalized.is_empty() {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::InvalidData,
            "tree file has an empty relative path",
        )));
    }
    Ok(normalized)
}

pub(crate) fn walk_error(error: walkdir::Error) -> Error {
    if let Some(inner) = error.io_error() {
        Error::Io(io::Error::new(inner.kind(), format!("{error}: {inner}")))
    } else {
        Error::Io(io::Error::from(error))
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    output
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::{sha256_bytes, sha256_file, tree_digest};

    #[test]
    fn byte_and_file_sha256_match_known_vectors() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("message");
        fs::write(&path, b"abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_bytes(b"abc"), expected);
        assert_eq!(sha256_file(&path).unwrap(), expected);
    }

    #[test]
    fn tree_digest_is_stable_across_creation_order() {
        let first = tempdir().unwrap();
        let second = tempdir().unwrap();

        fs::create_dir(first.path().join("nested")).unwrap();
        fs::write(first.path().join("a.txt"), b"alpha\n").unwrap();
        fs::write(first.path().join("nested/b.txt"), b"beta\n").unwrap();

        fs::create_dir(second.path().join("nested")).unwrap();
        fs::write(second.path().join("nested/b.txt"), b"beta\n").unwrap();
        fs::write(second.path().join("a.txt"), b"alpha\n").unwrap();

        let first_digest = tree_digest(first.path()).unwrap();
        let second_digest = tree_digest(second.path()).unwrap();
        assert_eq!(first_digest, second_digest);
        assert_eq!(
            first_digest.digest,
            "sha256:48a0877e64f07f616fe2843d428f61aae6144d0c0428622b4299f5417f8e3c6c"
        );
    }

    #[test]
    fn inventory_paths_always_use_forward_slashes() {
        let directory = tempdir().unwrap();
        fs::create_dir_all(directory.path().join("one/two")).unwrap();
        fs::write(directory.path().join("one/two/file.R"), b"f <- 1\n").unwrap();
        let digest = tree_digest(directory.path()).unwrap();
        assert_eq!(
            digest.files.keys().map(String::as_str).collect::<Vec<_>>(),
            ["one/two/file.R"]
        );
    }

    #[test]
    fn empty_tree_has_the_sha256_of_an_empty_inventory() {
        let directory = tempdir().unwrap();
        assert_eq!(
            tree_digest(directory.path()).unwrap().digest,
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn changing_one_file_changes_its_hash_and_the_tree_hash() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("source.R");
        fs::write(&path, b"value <- 1\n").unwrap();
        let before = tree_digest(directory.path()).unwrap();
        fs::write(&path, b"value <- 2\n").unwrap();
        let after = tree_digest(directory.path()).unwrap();
        assert_ne!(before.files["source.R"], after.files["source.R"]);
        assert_ne!(before.digest, after.digest);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_rejected_instead_of_followed() {
        use std::os::unix::fs::symlink;

        let directory = tempdir().unwrap();
        fs::write(directory.path().join("target"), b"contents").unwrap();
        symlink("target", directory.path().join("link")).unwrap();
        let error = tree_digest(directory.path()).unwrap_err();
        assert!(error.to_string().contains("not a regular file"));
    }

    #[test]
    fn missing_root_preserves_io_error_kind_and_cause() {
        let directory = tempdir().unwrap();
        let missing = directory.path().join("missing");
        let error = tree_digest(&missing).unwrap_err();
        let crate::Error::Io(io_error) = error else {
            panic!("expected I/O error, got {error:?}");
        };
        assert_eq!(io_error.kind(), std::io::ErrorKind::NotFound);
        let message = io_error.to_string();
        assert!(message.contains(&missing.display().to_string()));
        assert!(
            !message.ends_with("i/o error for operation"),
            "walk error should keep the underlying OS cause: {message}"
        );
    }
}
