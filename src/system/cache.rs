//! Pacman cache size inspection.

use crate::errors::RavenError;
use std::fs;
use std::io;
use std::path::Path;

/// The default package archive cache used by pacman.
pub const PACMAN_CACHE_DIRECTORY: &str = "/var/cache/pacman/pkg";

/// Recursively sums regular-file sizes below `path`.
///
/// Symbolic links and other special files are not followed or counted. An
/// iterative traversal avoids recursion depth limits and symlink cycles.
pub fn directory_size(path: impl AsRef<Path>) -> Result<u64, RavenError> {
    let mut pending = vec![path.as_ref().to_path_buf()];
    let mut total = 0_u64;

    while let Some(path) = pending.pop() {
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            for entry in fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
        } else if metadata.is_file() {
            total = total.checked_add(metadata.len()).ok_or_else(|| {
                RavenError::Io(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "directory size exceeds the supported byte range",
                ))
            })?;
        }
    }
    Ok(total)
}

/// Returns the size of `/var/cache/pacman/pkg` in bytes.
///
/// A cache directory that does not exist has a size of zero.
pub fn cache_size() -> Result<u64, RavenError> {
    match directory_size(PACMAN_CACHE_DIRECTORY) {
        Err(RavenError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        result => result,
    }
}

/// Returns whether a byte count is greater than a threshold in bytes.
pub fn exceeds_threshold_bytes(size_bytes: u64, threshold_bytes: u64) -> bool {
    size_bytes > threshold_bytes
}

/// Returns whether a byte count exceeds the configured threshold in GiB.
///
/// This matches RAVEN's `cache_warning_threshold_gb` configuration setting.
pub fn exceeds_threshold(size_bytes: u64, threshold_gb: u64) -> bool {
    let threshold_bytes = threshold_gb.saturating_mul(1024_u64.pow(3));
    exceeds_threshold_bytes(size_bytes, threshold_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recursively_counts_regular_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(directory.path().join("one.pkg"), [1_u8; 11]).expect("write file");
        fs::create_dir(directory.path().join("nested")).expect("create directory");
        fs::write(directory.path().join("nested/two.pkg"), [2_u8; 31]).expect("write file");

        assert_eq!(
            directory_size(directory.path()).expect("directory size"),
            42
        );
        assert!(exceeds_threshold_bytes(42, 41));
        assert!(!exceeds_threshold_bytes(42, 42));
        assert!(exceeds_threshold(1024_u64.pow(3) + 1, 1));
        assert!(!exceeds_threshold(1024_u64.pow(3), 1));
    }

    #[test]
    fn an_empty_directory_has_zero_size() {
        let directory = tempfile::tempdir().expect("tempdir");
        assert_eq!(directory_size(directory.path()).expect("directory size"), 0);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symbolic_links() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().expect("tempdir");
        fs::write(directory.path().join("file"), [0_u8; 8]).expect("write file");
        symlink(directory.path().join("file"), directory.path().join("link"))
            .expect("create symlink");
        symlink(directory.path(), directory.path().join("directory-link"))
            .expect("create directory symlink");

        assert_eq!(directory_size(directory.path()).expect("directory size"), 8);
    }
}
