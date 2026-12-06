//! Local Arch package archive validation and inspection.

use super::command_stdout;
use super::models::{Package, PackageSource};
use super::pacman::parse_package_info;
use crate::errors::RavenError;
use std::fs;
use std::path::{Path, PathBuf};

/// Validates a local package archive and returns its canonical path.
///
/// The path must identify an existing regular file whose name ends in
/// `.pkg.tar.zst`. No shell or external command is involved in validation.
pub fn validate_path(path: PathBuf) -> Result<PathBuf, RavenError> {
    let valid_extension = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.ends_with(".pkg.tar.zst"))
        .unwrap_or(false);
    if !valid_extension {
        return Err(RavenError::InvalidLocalPackage(format!(
            "`{}` does not have the .pkg.tar.zst extension",
            path.display()
        )));
    }

    let canonical = fs::canonicalize(&path).map_err(|error| {
        RavenError::InvalidLocalPackage(format!("cannot access `{}`: {error}", path.display()))
    })?;
    let metadata = fs::metadata(&canonical).map_err(|error| {
        RavenError::InvalidLocalPackage(format!(
            "cannot inspect `{}`: {error}",
            canonical.display()
        ))
    })?;
    if !metadata.is_file() {
        return Err(RavenError::InvalidLocalPackage(format!(
            "`{}` is not a regular file",
            canonical.display()
        )));
    }
    Ok(canonical)
}

/// Reads a local archive's metadata with `pacman -Qip`.
pub fn metadata(path: impl AsRef<Path>) -> Result<Package, RavenError> {
    let path = validate_path(path.as_ref().to_path_buf())?;
    let path_string = path.to_str().ok_or_else(|| {
        RavenError::InvalidLocalPackage("the canonical package path is not valid UTF-8".to_owned())
    })?;
    let output = command_stdout("pacman", &["-Qip", path_string])?;
    Ok(parse_package_info(
        &output,
        PackageSource::Local,
        path_string,
        Some(path_string.to_owned()),
    ))
}

/// Prints pacman's local installation plans without installing the archives.
pub fn preview_install(packages: &[Package]) -> Result<String, RavenError> {
    let mut combined = String::new();
    for package in packages {
        let path = validate_path(PathBuf::from(package.command_reference()))?;
        let path_string = path.to_str().ok_or_else(|| {
            RavenError::InvalidLocalPackage(
                "the canonical package path is not valid UTF-8".to_owned(),
            )
        })?;
        let output = command_stdout("pacman", &["-U", "--print", "--", path_string])?;
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&output);
    }
    Ok(combined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_canonicalizes_a_package_archive() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("demo-1.0-1-x86_64.pkg.tar.zst");
        fs::write(&path, b"not installed by this test").expect("write fixture");
        let validated = validate_path(path).expect("valid archive path");
        assert!(validated.is_absolute());
        assert!(validated.ends_with("demo-1.0-1-x86_64.pkg.tar.zst"));
    }

    #[test]
    fn rejects_wrong_extensions_and_non_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        let wrong_extension = directory.path().join("demo.tar.gz");
        fs::write(&wrong_extension, b"fixture").expect("write fixture");
        assert!(matches!(
            validate_path(wrong_extension),
            Err(RavenError::InvalidLocalPackage(_))
        ));

        let directory_path = directory.path().join("directory.pkg.tar.zst");
        fs::create_dir(&directory_path).expect("create directory");
        assert!(matches!(
            validate_path(directory_path),
            Err(RavenError::InvalidLocalPackage(_))
        ));
    }

    #[test]
    fn rejects_a_missing_archive() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("missing.pkg.tar.zst");
        assert!(matches!(
            validate_path(path),
            Err(RavenError::InvalidLocalPackage(_))
        ));
    }

    #[test]
    fn parses_local_package_metadata_fixture() {
        let output = concat!(
            "Name            : demo\n",
            "Version         : 1.0-1\n",
            "Description     : Local demo\n",
            "Architecture    : x86_64\n",
            "Depends On      : glibc\n",
            "Optional Deps   : None\n",
            "Installed Size  : 10 KiB\n",
        );
        let package = parse_package_info(
            output,
            PackageSource::Local,
            "demo",
            Some("/tmp/demo.pkg.tar.zst".to_owned()),
        );
        assert_eq!(package.source, PackageSource::Local);
        assert_eq!(package.repository, "local");
        assert_eq!(package.reference.as_deref(), Some("/tmp/demo.pkg.tar.zst"));
        assert_eq!(package.installed_size, Some(10_240));
    }
}
