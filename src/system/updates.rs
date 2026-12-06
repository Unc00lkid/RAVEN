//! Update discovery through yay.

use crate::errors::RavenError;
use crate::package::command_stdout;
use crate::package::models::{PackageSource, UpdateInfo};
use crate::package::pacman::foreign_names;
use std::collections::HashSet;

/// Lists both repository and AUR updates using `yay -Qu`.
///
/// Repository-qualified yay output is used directly. Unqualified package names
/// are classified using the foreign-package set from `pacman -Qm`, never by
/// guessing from package-name suffixes.
pub fn check(aur_helper: &str) -> Result<Vec<UpdateInfo>, RavenError> {
    if aur_helper.trim().is_empty() {
        return Err(RavenError::Configuration(
            "AUR helper command must not be blank".to_owned(),
        ));
    }
    let updates = command_stdout(aur_helper, &["-Qu"])?;
    let foreign = foreign_names()?;
    Ok(parse_updates(&updates, &foreign))
}

/// Arguments used to perform a full system upgrade after user confirmation.
pub const fn command_args() -> [&'static str; 1] {
    ["-Syu"]
}

fn parse_updates(output: &str, foreign: &HashSet<String>) -> Vec<UpdateInfo> {
    output
        .lines()
        .filter_map(|line| parse_update(line, foreign))
        .collect()
}

fn parse_update(line: &str, foreign: &HashSet<String>) -> Option<UpdateInfo> {
    let line = line.trim();
    if line.is_empty() || line.starts_with("::") || line.starts_with("->") {
        return None;
    }
    let (installed, new) = line.split_once("->")?;
    let mut installed = installed.split_whitespace();
    let identifier = installed.next()?;
    let current_version = installed.next()?;
    if installed.next().is_some() {
        return None;
    }
    let new_version = new.split_whitespace().next()?;
    if identifier.is_empty() || current_version.is_empty() || new_version.is_empty() {
        return None;
    }

    let (repository, name) = identifier
        .split_once('/')
        .map_or((None, identifier), |(repository, name)| {
            (Some(repository), name)
        });
    if name.is_empty() {
        return None;
    }
    let source = match repository {
        Some(repository) if repository.eq_ignore_ascii_case("aur") => PackageSource::Aur,
        Some(_) => PackageSource::Official,
        None if foreign.contains(name) => PackageSource::Aur,
        None => PackageSource::Official,
    };

    Some(UpdateInfo {
        name: name.to_owned(),
        current_version: current_version.to_owned(),
        new_version: new_version.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repository_and_aur_updates() {
        let foreign = HashSet::from(["foreign-demo".to_owned(), "demo-git".to_owned()]);
        let output = concat!(
            ":: Searching AUR for updates...\n",
            ":: Searching databases for updates...\n",
            "core/pacman 7.0-1 -> 7.1-1\n",
            "demo-git 1.0-1 -> 2.0-1\n",
            "aur/foreign-demo 3.0-1 -> 3.1-1\n",
            " -> Flagged Out Of Date AUR Packages: ignored\n",
            "not an update\n",
        );
        let updates = parse_updates(output, &foreign);
        assert_eq!(updates.len(), 3);
        assert_eq!(updates[0].name, "pacman");
        assert_eq!(updates[0].current_version, "7.0-1");
        assert_eq!(updates[0].new_version, "7.1-1");
        assert_eq!(updates[0].source, PackageSource::Official);
        assert_eq!(updates[1].name, "demo-git");
        assert_eq!(updates[1].source, PackageSource::Aur);
        assert_eq!(updates[2].name, "foreign-demo");
        assert_eq!(updates[2].source, PackageSource::Aur);
    }

    #[test]
    fn an_unqualified_name_does_not_imply_an_aur_source() {
        let updates = parse_updates("demo-git 1 -> 2\n", &HashSet::new());
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].source, PackageSource::Official);
    }

    #[test]
    fn malformed_update_lines_are_ignored() {
        let foreign = HashSet::new();
        assert!(parse_updates("demo 1 ->\n", &foreign).is_empty());
        assert!(parse_updates("demo -> 2\n", &foreign).is_empty());
        assert!(parse_updates("demo 1 extra -> 2\n", &foreign).is_empty());
        assert!(parse_updates("demo 1 2\n", &foreign).is_empty());
    }

    #[test]
    fn full_upgrade_arguments_are_stable() {
        assert_eq!(command_args(), ["-Syu"]);
    }
}
