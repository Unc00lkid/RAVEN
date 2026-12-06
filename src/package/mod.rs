//! Package source implementations and shared process handling.

pub mod aur;
pub mod flatpak;
pub mod local;
pub mod models;
pub mod pacman;
pub mod search;

use crate::errors::{command_failure, RavenError};
use models::{Package, PackageSource};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// Returns whether `command` names an executable available on `PATH`, or an
/// executable file when an absolute or relative path is supplied.
///
/// A configured helper such as `./tools/yay` is evaluated relative to the
/// current working directory; a bare name such as `yay` is looked up on `PATH`.
pub fn command_exists(command: impl AsRef<Path>) -> bool {
    let command = command.as_ref();
    if command.as_os_str().is_empty() {
        return false;
    }

    if command.is_absolute() || command.components().count() > 1 {
        return is_executable_file(command);
    }

    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path)
        .map(|directory| directory.join(command))
        .any(|candidate| is_executable_file(&candidate))
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

/// Dispatches package details for repository-backed sources.
///
/// Flatpak details additionally require a remote and should be obtained with
/// [`flatpak::details`]. Local package files should be read with
/// [`local::metadata`].
pub fn details(name: &str, source: PackageSource, aur_helper: &str) -> Result<Package, RavenError> {
    match source {
        PackageSource::Official => pacman::details(name),
        PackageSource::Aur => aur::details(name, aur_helper),
        PackageSource::Flatpak | PackageSource::Local => Err(RavenError::Configuration(format!(
            "{source} package details require a source-specific reference"
        ))),
    }
}

pub(crate) fn validate_query(query: &str) -> Result<&str, RavenError> {
    let query = query.trim();
    if query.is_empty() {
        Err(RavenError::Configuration(
            "search query must not be blank".to_owned(),
        ))
    } else {
        Ok(query)
    }
}

pub(crate) fn command_output(program: &str, args: &[&str]) -> Result<Output, RavenError> {
    Command::new(program)
        .args(args)
        // Pacman and its helpers localize field names and decimal separators.
        // Stable, English output makes the parsers independent of user locale.
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                RavenError::MissingCommand(program.to_owned())
            } else {
                RavenError::Io(error)
            }
        })
}

pub(crate) fn command_stdout(program: &str, args: &[&str]) -> Result<String, RavenError> {
    let output = command_output(program, args)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(command_error(program, args, &output))
    }
}

pub(crate) fn command_error(program: &str, args: &[&str], output: &Output) -> RavenError {
    let command = std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    let stderr = String::from_utf8_lossy(&output.stderr);
    command_failure(&command, output.status, &stderr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn command_exists_accepts_an_executable_path() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("tempdir");
        let executable = directory.path().join("helper");
        fs::write(&executable, "fixture").expect("write fixture");
        let mut permissions = fs::metadata(&executable).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&executable, permissions).expect("permissions");
        assert!(command_exists(&executable));

        let plain_file = directory.path().join("plain");
        fs::write(&plain_file, "fixture").expect("write fixture");
        assert!(!command_exists(&plain_file));
    }

    #[test]
    fn blank_queries_are_rejected() {
        assert!(matches!(
            validate_query(" \t\n"),
            Err(RavenError::Configuration(_))
        ));
        assert_eq!(validate_query("  hello  ").expect("valid query"), "hello");
    }
}
