//! Read-only checks for package-management build dependencies.

use crate::errors::RavenError;
use crate::package::{command_error, command_exists, command_output};

/// Returns whether the `base-devel` package is currently installed.
pub fn base_devel_installed() -> bool {
    command_exists("pacman") && package_is_installed("base-devel").unwrap_or(false)
}

/// Returns whether the `git` package is currently installed.
pub fn git_installed() -> bool {
    command_exists("pacman") && package_is_installed("git").unwrap_or(false)
}

fn package_is_installed(name: &str) -> Result<bool, RavenError> {
    let args = ["-Q", name];
    match command_output("pacman", &args) {
        Ok(output) if output.status.success() => Ok(true),
        Ok(output) if output.status.code() == Some(1) => Ok(false),
        Ok(output) => Err(command_error("pacman", &args, &output)),
        Err(RavenError::MissingCommand(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependency_checks_never_install_anything() {
        // These checks are read-only (`pacman -Q`) and must simply return a
        // boolean on both Arch and non-Arch test environments.
        let _ = base_devel_installed();
        let _ = git_installed();
    }
}
