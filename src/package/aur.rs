//! AUR operations delegated to a configured yay-compatible helper.

use super::models::{Package, PackageSource};
use super::pacman::{is_installed, parse_package_info, parse_search};
use super::{command_stdout, validate_query};
use crate::errors::RavenError;

/// Searches only the AUR through the configured helper.
pub fn search(query: &str, helper: &str) -> Result<Vec<Package>, RavenError> {
    let query = validate_query(query)?;
    validate_helper(helper)?;
    let output = command_stdout(helper, &["-Ss", "--aur", query])?;
    Ok(parse_search(&output, PackageSource::Aur))
}

/// Reads AUR package metadata through the configured helper.
pub fn details(name: &str, helper: &str) -> Result<Package, RavenError> {
    validate_helper(helper)?;
    let output = command_stdout(helper, &["-Si", "--aur", name])?;
    let mut package = parse_package_info(&output, PackageSource::Aur, name, None);
    package.installed = is_installed(&package.name)?;
    Ok(package)
}

/// Reads real AUR metadata for the confirmation screen without starting a build.
///
/// Yay delegates `--print` to pacman, which cannot resolve AUR targets. There is
/// no safe read-only yay option that prints the complete AUR build transaction.
/// Callers must therefore label this metadata as an incomplete preview and let
/// yay present its real dependency/build plan interactively before installation.
pub fn preview_install(packages: &[Package], helper: &str) -> Result<String, RavenError> {
    if packages.is_empty() {
        return Ok(String::new());
    }
    validate_helper(helper)?;
    let mut combined = String::new();
    for package in packages {
        let output = command_stdout(helper, &["-Si", "--aur", "--", package.command_reference()])?;
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&output);
    }
    Ok(combined)
}

fn validate_helper(helper: &str) -> Result<(), RavenError> {
    if helper.trim().is_empty() {
        Err(RavenError::Configuration(
            "AUR helper command must not be blank".to_owned(),
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aur_search_fixture() {
        let output = concat!(
            "aur/demo-bin 3.1-1 (+12 0.42%) [installed]\n",
            "    A demo binary from the AUR\n",
            "aur/demo-git 1.0.r2-1 (+1 0.00%)\n",
            "    Development version\n",
        );
        let packages = parse_search(output, PackageSource::Aur);
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].source, PackageSource::Aur);
        assert_eq!(packages[0].name, "demo-bin");
        assert_eq!(packages[0].repository, "aur");
        assert!(packages[0].installed);
        assert_eq!(packages[1].description, "Development version");
    }

    #[test]
    fn aur_details_always_have_the_aur_repository() {
        let output = concat!(
            "Repository      : None\n",
            "Name            : demo\n",
            "Version         : 1.0-1\n",
            "Description     : Demo\n",
            "Architecture    : any\n",
            "Depends On      : foo\n",
        );
        let package = parse_package_info(output, PackageSource::Aur, "demo", None);
        assert_eq!(package.source, PackageSource::Aur);
        assert_eq!(package.repository, "aur");
        assert_eq!(package.dependencies, ["foo"]);
    }

    #[test]
    fn rejects_a_blank_helper_without_running_a_command() {
        let error = search("demo", "  ").expect_err("blank helper must fail");
        assert!(matches!(error, RavenError::Configuration(_)));
    }
}
