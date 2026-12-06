//! Flatpak search, metadata, remotes, and installation previews.

use super::models::{Package, PackageSource};
use super::pacman::parse_size;
use super::{command_error, command_output, command_stdout, validate_query};
use crate::errors::RavenError;
use std::collections::BTreeMap;

/// Searches configured Flatpak remotes for applications.
pub fn search(query: &str) -> Result<Vec<Package>, RavenError> {
    let query = validate_query(query)?;
    let output = command_stdout(
        "flatpak",
        &[
            "search",
            "--columns=application,name,description,version,remotes",
            query,
        ],
    )?;
    Ok(parse_search(&output))
}

/// Reads application metadata using the package's remote and application ID.
pub fn details(package: &Package) -> Result<Package, RavenError> {
    let remote = package
        .repository
        .split(',')
        .next()
        .map(str::trim)
        .filter(|remote| !remote.is_empty())
        .ok_or_else(|| {
            RavenError::Configuration(format!(
                "Flatpak package `{}` has no remote",
                package.command_reference()
            ))
        })?;
    details_remote(remote, package.command_reference())
}

/// Reads application metadata from an explicitly named remote.
pub fn details_remote(remote: &str, reference: &str) -> Result<Package, RavenError> {
    let output = command_stdout("flatpak", &["remote-info", remote, reference])?;
    let mut package = parse_remote_info(&output, remote, reference);
    package.installed = is_installed(reference)?;
    Ok(package)
}

fn is_installed(reference: &str) -> Result<bool, RavenError> {
    let args = ["info", reference];
    let output = command_output("flatpak", &args)?;
    if output.status.success() {
        Ok(true)
    } else if output.status.code() == Some(1) {
        Ok(false)
    } else {
        Err(command_error("flatpak", &args, &output))
    }
}

/// Lists installed Flatpak applications.
pub fn installed() -> Result<Vec<Package>, RavenError> {
    let output = command_stdout(
        "flatpak",
        &[
            "list",
            "--app",
            "--columns=application,name,description,version,origin,size",
        ],
    )?;
    Ok(parse_installed(&output))
}

/// Lists the names of configured Flatpak remotes.
pub fn remotes() -> Result<Vec<String>, RavenError> {
    let output = command_stdout("flatpak", &["remotes", "--columns=name"])?;
    Ok(parse_remotes(&output))
}

/// Runs Flatpak's dry-run installation planner for each selected application.
pub fn preview_install(packages: &[Package]) -> Result<String, RavenError> {
    let mut combined = String::new();
    for package in packages {
        let remote = package
            .repository
            .split(',')
            .next()
            .map(str::trim)
            .filter(|remote| !remote.is_empty())
            .ok_or_else(|| {
                RavenError::Configuration(format!(
                    "Flatpak package `{}` has no remote",
                    package.command_reference()
                ))
            })?;
        let args = [
            "install",
            "--dry-run",
            "--",
            remote,
            package.command_reference(),
        ];
        let output = command_stdout("flatpak", &args)?;
        append_output(&mut combined, &output);
    }
    Ok(combined)
}

/// Runs Flatpak's dry-run removal planner without removing applications.
///
/// Flatpak does not have pacman-style recursive dependency removal for a selected
/// application, so `with_deps` is accepted for interface parity but not used.
pub fn preview_remove(packages: &[Package], with_deps: bool) -> Result<String, RavenError> {
    let mut combined = String::new();
    for package in packages {
        let args = ["uninstall", "--dry-run", "--", package.command_reference()];
        let output = command_stdout("flatpak", &args)?;
        append_output(&mut combined, &output);
    }
    if with_deps && !packages.is_empty() {
        let output = command_stdout("flatpak", &["uninstall", "--unused", "--dry-run"])?;
        append_output(&mut combined, &output);
    }
    Ok(combined)
}

fn append_output(combined: &mut String, output: &str) {
    if !combined.is_empty() && !combined.ends_with('\n') {
        combined.push('\n');
    }
    combined.push_str(output);
}

fn parse_search(output: &str) -> Vec<Package> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split('\t').map(str::trim).collect();
            if fields.len() < 5 {
                return None;
            }
            let reference = fields[0];
            if reference.is_empty()
                || reference.eq_ignore_ascii_case("application")
                || reference.eq_ignore_ascii_case("application id")
            {
                return None;
            }

            let human_name = fields[1];
            let mut package = Package::new(
                if human_name.is_empty() {
                    reference
                } else {
                    human_name
                },
                PackageSource::Flatpak,
            );
            package.reference = Some(reference.to_owned());
            package.description = fields[2].to_owned();
            package.version = fields[3].to_owned();
            package.repository = fields[4].to_owned();
            Some(package)
        })
        .collect()
}

fn parse_installed(output: &str) -> Vec<Package> {
    output
        .lines()
        .filter_map(|line| {
            let fields = line.split('\t').map(str::trim).collect::<Vec<_>>();
            if fields.len() < 6 || fields[0].eq_ignore_ascii_case("application") {
                return None;
            }
            let reference = fields[0];
            if reference.is_empty() {
                return None;
            }
            let human_name = fields[1];
            let mut package = Package::new(
                if human_name.is_empty() {
                    reference
                } else {
                    human_name
                },
                PackageSource::Flatpak,
            );
            package.reference = Some(reference.to_owned());
            package.description = fields[2].to_owned();
            package.version = fields[3].to_owned();
            package.repository = fields[4].to_owned();
            package.installed_size = parse_size(fields[5]);
            package.installed = true;
            Some(package)
        })
        .collect()
}

fn parse_remote_info(output: &str, remote: &str, reference: &str) -> Package {
    let mut fields = BTreeMap::<String, String>::new();
    let mut heading = None;

    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            if is_remote_info_key(key) {
                fields.insert(key.to_owned(), value.trim().to_owned());
                continue;
            }
        }
        if heading.is_none() {
            heading = Some(line.to_owned());
        }
    }

    let heading_parts = heading.as_deref().and_then(|value| value.split_once(" - "));
    let name = heading_parts
        .map(|(name, _)| name)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(reference);
    let description = heading_parts
        .map(|(_, description)| description)
        .unwrap_or_default();

    let mut package = Package::new(name, PackageSource::Flatpak);
    package.reference = Some(reference.to_owned());
    package.description = description.to_owned();
    package.repository = fields
        .get("Origin")
        .filter(|origin| !origin.is_empty())
        .cloned()
        .unwrap_or_else(|| remote.to_owned());
    package.version = fields.get("Version").cloned().unwrap_or_default();
    package.architecture = fields.get("Arch").cloned();
    package.download_size = fields.get("Download").and_then(|value| parse_size(value));
    package.installed_size = fields.get("Installed").and_then(|value| parse_size(value));
    if let Some(runtime) = fields.get("Runtime").filter(|runtime| !runtime.is_empty()) {
        package.dependencies.push(runtime.clone());
    }
    package
}

fn is_remote_info_key(key: &str) -> bool {
    matches!(
        key,
        "ID" | "Ref"
            | "Arch"
            | "Branch"
            | "Version"
            | "License"
            | "Origin"
            | "Collection"
            | "Installation"
            | "Download"
            | "Installed"
            | "Runtime"
            | "Sdk"
            | "Date"
            | "Subject"
            | "Commit"
    )
}

fn parse_remotes(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.eq_ignore_ascii_case("name"))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tab_separated_search_results() {
        let output = concat!(
            "Application ID\tName\tDescription\tVersion\tRemotes\n",
            "org.example.Demo\tDemo Application\tA useful demo\t1.2.3\tflathub\n",
            "org.example.Empty\t\tDescription only\t\tflathub,beta\n",
            "malformed line without tabs\n",
        );
        let packages = parse_search(output);
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "Demo Application");
        assert_eq!(packages[0].reference.as_deref(), Some("org.example.Demo"));
        assert_eq!(packages[0].description, "A useful demo");
        assert_eq!(packages[0].version, "1.2.3");
        assert_eq!(packages[0].repository, "flathub");
        assert_eq!(packages[0].source, PackageSource::Flatpak);
        assert_eq!(packages[1].name, "org.example.Empty");
        assert_eq!(packages[1].repository, "flathub,beta");
    }

    #[test]
    fn parses_installed_applications_and_sizes() {
        let output = "org.example.Demo\tDemo\tUseful demo\t1.2.3\tflathub\t2.0 MiB\n";
        let packages = parse_installed(output);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "Demo");
        assert_eq!(packages[0].installed_size, Some(2_097_152));
        assert!(packages[0].installed);
    }

    #[test]
    fn parses_remote_info_fixture() {
        let output = concat!(
            "Demo Application - A useful demo\n",
            "\n",
            "        ID: org.example.Demo\n",
            "       Ref: app/org.example.Demo/x86_64/stable\n",
            "      Arch: x86_64\n",
            "    Branch: stable\n",
            "   Version: 1.2.3\n",
            "  Download: 1.5 MB\n",
            " Installed: 2 MiB\n",
            "   Runtime: org.freedesktop.Platform/x86_64/23.08\n",
        );
        let package = parse_remote_info(output, "flathub", "org.example.Demo");
        assert_eq!(package.name, "Demo Application");
        assert_eq!(package.description, "A useful demo");
        assert_eq!(package.repository, "flathub");
        assert_eq!(package.architecture.as_deref(), Some("x86_64"));
        assert_eq!(package.version, "1.2.3");
        assert_eq!(package.download_size, Some(1_500_000));
        assert_eq!(package.installed_size, Some(2_097_152));
        assert_eq!(
            package.dependencies,
            ["org.freedesktop.Platform/x86_64/23.08"]
        );
    }

    #[test]
    fn parses_remote_names_and_ignores_header() {
        assert_eq!(parse_remotes("Name\nflathub\nbeta\n"), ["flathub", "beta"]);
    }

    #[test]
    fn appends_multiple_previews_with_a_separator() {
        let mut output = String::from("first");
        append_output(&mut output, "second\n");
        assert_eq!(output, "first\nsecond\n");
    }
}
