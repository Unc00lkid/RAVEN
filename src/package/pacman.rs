//! Official pacman repositories and installed pacman packages.

use super::models::{Package, PackageSource};
use super::{command_error, command_output, command_stdout, validate_query};
use crate::errors::RavenError;
use std::collections::{BTreeMap, HashSet};

/// Searches the configured official pacman repositories.
pub fn search(query: &str) -> Result<Vec<Package>, RavenError> {
    let query = validate_query(query)?;
    let output = command_stdout("pacman", &["-Ss", query])?;
    Ok(parse_search(&output, PackageSource::Official))
}

/// Reads package metadata from `pacman -Si`.
pub fn details(name: &str) -> Result<Package, RavenError> {
    let output = command_stdout("pacman", &["-Si", name])?;
    let mut package = parse_package_info(&output, PackageSource::Official, name, None);
    package.installed = is_installed(&package.name)?;
    Ok(package)
}

/// Lists installed pacman packages and marks foreign packages as AUR packages.
///
/// Arch does not record whether a foreign package originally came from the AUR;
/// the package model therefore uses `Aur` for names reported by `pacman -Qm`.
pub fn installed() -> Result<Vec<Package>, RavenError> {
    let installed = command_stdout("pacman", &["-Q"])?;
    let information = command_stdout("pacman", &["-Qi"])?;
    let foreign = foreign_names()?;
    let mut packages = parse_installed(&installed, &foreign, PackageSource::Official);
    let detailed = parse_installed_info(&information, &foreign);
    for package in &mut packages {
        if let Some(details) = detailed.iter().find(|details| details.name == package.name) {
            package.description = details.description.clone();
            package.architecture = details.architecture.clone();
            package.installed_size = details.installed_size;
            package.dependencies = details.dependencies.clone();
            package.optional_dependencies = details.optional_dependencies.clone();
        }
    }
    Ok(packages)
}

/// Reads installed package metadata from `pacman -Qi`.
pub fn installed_details(name: &str) -> Result<Package, RavenError> {
    let output = command_stdout("pacman", &["-Qi", name])?;
    let foreign = foreign_names()?;
    let mut package = parse_package_info(&output, PackageSource::Official, name, None);
    package.installed = true;
    if foreign.contains(package.name.as_str()) {
        package.source = PackageSource::Aur;
        package.repository = "aur".to_owned();
    }
    Ok(package)
}

/// Prints pacman's installation plan without confirming or installing anything.
pub fn preview_install(packages: &[Package]) -> Result<String, RavenError> {
    if packages.is_empty() {
        return Ok(String::new());
    }
    let mut args = vec!["-S", "--print", "--"];
    args.extend(packages.iter().map(Package::command_reference));
    command_stdout("pacman", &args)
}

/// Prints pacman's removal plan without confirming or removing anything.
pub fn preview_remove(packages: &[Package], with_deps: bool) -> Result<String, RavenError> {
    if packages.is_empty() {
        return Ok(String::new());
    }
    let mut args = vec![if with_deps { "-Rs" } else { "-R" }, "--print", "--"];
    args.extend(packages.iter().map(Package::command_reference));
    command_stdout("pacman", &args)
}

pub(crate) fn foreign_names() -> Result<HashSet<String>, RavenError> {
    let output = command_output("pacman", &["-Qm"])?;
    if output.status.success() || output.status.code() == Some(1) {
        Ok(parse_foreign_names(&String::from_utf8_lossy(
            &output.stdout,
        )))
    } else {
        Err(command_error("pacman", &["-Qm"], &output))
    }
}

pub(crate) fn is_installed(name: &str) -> Result<bool, RavenError> {
    let args = ["-Q", name];
    let output = command_output("pacman", &args)?;
    if output.status.success() {
        Ok(true)
    } else if output.status.code() == Some(1) {
        // `pacman -Q` uses status 1 when the queried package is not installed.
        Ok(false)
    } else {
        Err(command_error("pacman", &args, &output))
    }
}

pub(crate) fn parse_search(output: &str, source: PackageSource) -> Vec<Package> {
    let mut packages = Vec::new();
    let mut current: Option<Package> = None;

    for line in output.lines() {
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if indented {
            if let Some(package) = current.as_mut() {
                let text = line.trim();
                if !text.is_empty() {
                    if !package.description.is_empty() {
                        package.description.push(' ');
                    }
                    package.description.push_str(text);
                }
            }
            continue;
        }

        if let Some(package) = parse_search_header(line, source) {
            if let Some(previous) = current.replace(package) {
                packages.push(previous);
            }
        }
    }

    if let Some(package) = current {
        packages.push(package);
    }
    packages
}

fn parse_search_header(line: &str, source: PackageSource) -> Option<Package> {
    let mut fields = line.split_whitespace();
    let identifier = fields.next()?;
    let (repository, name) = identifier.split_once('/')?;
    if repository.is_empty() || name.is_empty() {
        return None;
    }
    let version = fields.next()?;
    let installed = fields.any(|field| {
        field == "[installed]"
            || field.starts_with("[installed:")
            || field == "(Installed)"
            || field.starts_with("(Installed:")
    });

    let mut package = Package::new(name, source);
    package.repository = repository.to_owned();
    package.version = version.to_owned();
    package.installed = installed;
    Some(package)
}

fn parse_installed(
    output: &str,
    foreign: &HashSet<String>,
    default_source: PackageSource,
) -> Vec<Package> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            let version = fields.next()?;
            let source = if foreign.contains(name) {
                PackageSource::Aur
            } else {
                default_source
            };
            let mut package = Package::new(name, source);
            package.version = version.to_owned();
            package.installed = true;
            if source == PackageSource::Aur {
                package.repository = "aur".to_owned();
            }
            Some(package)
        })
        .collect()
}

fn parse_installed_info(output: &str, foreign: &HashSet<String>) -> Vec<Package> {
    output
        .split("\n\n")
        .filter(|record| record.contains("Name"))
        .map(|record| {
            let mut package = parse_package_info(record, PackageSource::Official, "", None);
            package.installed = true;
            if foreign.contains(package.name.as_str()) {
                package.source = PackageSource::Aur;
                package.repository = "aur".to_owned();
            }
            package
        })
        .filter(|package| !package.name.is_empty())
        .collect()
}

pub(crate) fn parse_foreign_names(output: &str) -> HashSet<String> {
    output
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn parse_package_info(
    output: &str,
    source: PackageSource,
    fallback_name: &str,
    reference: Option<String>,
) -> Package {
    let fields = parse_info_fields(output);
    let name = first_value(&fields, "Name").unwrap_or(fallback_name);
    let mut package = Package::new(name, source);
    package.version = first_value(&fields, "Version")
        .unwrap_or_default()
        .to_owned();
    package.description = joined_value(&fields, "Description");
    package.repository = first_value(&fields, "Repository")
        .filter(|value| !is_none_value(value))
        .unwrap_or_default()
        .to_owned();
    package.architecture = first_value(&fields, "Architecture")
        .filter(|value| !is_none_value(value))
        .map(str::to_owned);
    package.download_size = first_value(&fields, "Download Size").and_then(parse_size);
    package.installed_size = first_value(&fields, "Installed Size").and_then(parse_size);
    package.dependencies = list_values(&fields, "Depends On")
        .into_iter()
        .flat_map(|value| {
            value
                .split_whitespace()
                .filter(|dependency| !is_none_value(dependency))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    package.optional_dependencies = list_values(&fields, "Optional Deps")
        .into_iter()
        .filter(|value| !is_none_value(value))
        .map(str::to_owned)
        .collect();
    package.reference = reference;

    match source {
        PackageSource::Aur => package.repository = "aur".to_owned(),
        PackageSource::Local => package.repository = "local".to_owned(),
        PackageSource::Official | PackageSource::Flatpak => {}
    }
    package
}

type InfoFields = BTreeMap<String, Vec<String>>;

fn parse_info_fields(output: &str) -> InfoFields {
    let mut fields = InfoFields::new();
    let mut current_key: Option<String> = None;

    for line in output.lines() {
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !indented {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim();
                if key.is_empty() {
                    current_key = None;
                    continue;
                }
                current_key = Some(key.to_owned());
                let values = fields.entry(key.to_owned()).or_default();
                let value = value.trim();
                if !value.is_empty() {
                    values.push(value.to_owned());
                }
                continue;
            }
            current_key = None;
            continue;
        }

        if let Some(key) = current_key.as_ref() {
            let value = line.trim();
            if !value.is_empty() {
                fields
                    .entry(key.clone())
                    .or_default()
                    .push(value.to_owned());
            }
        }
    }
    fields
}

fn first_value<'a>(fields: &'a InfoFields, key: &str) -> Option<&'a str> {
    fields.get(key)?.first().map(String::as_str)
}

fn joined_value(fields: &InfoFields, key: &str) -> String {
    list_values(fields, key).join(" ")
}

fn list_values<'a>(fields: &'a InfoFields, key: &str) -> Vec<&'a str> {
    fields
        .get(key)
        .map(|values| values.iter().map(String::as_str).collect())
        .unwrap_or_default()
}

fn is_none_value(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("none") || value.trim().is_empty()
}

pub(crate) fn parse_size(value: &str) -> Option<u64> {
    let value = value.trim();
    if is_none_value(value) {
        return None;
    }
    let split = value
        .find(|character: char| !(character.is_ascii_digit() || matches!(character, '.' | ',')))
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(split);
    if number.is_empty() {
        return None;
    }
    let normalized;
    let number = if number.contains(',') && !number.contains('.') {
        normalized = number.replace(',', ".");
        normalized.as_str()
    } else {
        number
    };
    let number: f64 = number.parse().ok()?;
    let multiplier = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1_u64,
        "kib" => 1024,
        "mib" => 1024 * 1024,
        "gib" => 1024 * 1024 * 1024,
        "tib" => 1024_u64.pow(4),
        "kb" | "k" => 1000,
        "mb" | "m" => 1000 * 1000,
        "gb" | "g" => 1000_u64.pow(3),
        "tb" | "t" => 1000_u64.pow(4),
        _ => return None,
    };

    let bytes = number * multiplier as f64;
    if !bytes.is_finite() || bytes < 0.0 || bytes > u64::MAX as f64 {
        return None;
    }
    Some(bytes.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_results_and_wrapped_descriptions() {
        let output = concat!(
            "core/demo 1.2-1 (base) [installed]\n",
            "    A useful demo package with a description\n",
            "    that continues on another line.\n",
            "extra/other 2.0-1 [installed: 1.9-1]\n",
            "    Other package.\n",
        );
        let packages = parse_search(output, PackageSource::Official);
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "demo");
        assert_eq!(packages[0].repository, "core");
        assert_eq!(packages[0].version, "1.2-1");
        assert!(packages[0].installed);
        assert_eq!(
            packages[0].description,
            "A useful demo package with a description that continues on another line."
        );
        assert!(packages[1].installed);
    }

    #[test]
    fn ignores_malformed_search_lines() {
        assert!(parse_search("not a package header\n", PackageSource::Official).is_empty());
        assert!(parse_search("core/missing-version\n", PackageSource::Official).is_empty());
    }

    #[test]
    fn parses_sync_package_info_and_sizes() {
        let output = concat!(
            "Repository      : core\n",
            "Name            : demo\n",
            "Version         : 2.4-1\n",
            "Description     : A demo package\n",
            "                  with more detail\n",
            "Architecture    : x86_64\n",
            "Depends On      : glibc  libfoo>=2  None\n",
            "Optional Deps   : bar: enables bar support\n",
            "                  baz: enables baz support\n",
            "Download Size   : 1.50 MiB\n",
            "Installed Size  : 512 KiB\n",
        );
        let package = parse_package_info(output, PackageSource::Official, "fallback", None);
        assert_eq!(package.name, "demo");
        assert_eq!(package.repository, "core");
        assert_eq!(package.description, "A demo package with more detail");
        assert_eq!(package.architecture.as_deref(), Some("x86_64"));
        assert_eq!(package.download_size, Some(1_572_864));
        assert_eq!(package.installed_size, Some(524_288));
        assert_eq!(package.dependencies, ["glibc", "libfoo>=2"]);
        assert_eq!(
            package.optional_dependencies,
            ["bar: enables bar support", "baz: enables baz support"]
        );
    }

    #[test]
    fn parses_installed_versions_and_foreign_sources() {
        let foreign = parse_foreign_names("foreign-demo 1.0-1\n");
        let packages = parse_installed(
            "demo 2.0-1\nforeign-demo 1.0-1\n",
            &foreign,
            PackageSource::Official,
        );
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].source, PackageSource::Official);
        assert!(packages[0].installed);
        assert_eq!(packages[1].source, PackageSource::Aur);
        assert_eq!(packages[1].repository, "aur");
    }

    #[test]
    fn parses_installed_information_records() {
        let foreign = HashSet::new();
        let output = concat!(
            "Name            : first\n",
            "Version         : 1.0-1\n",
            "Description     : First package\n",
            "Installed Size  : 10 KiB\n\n",
            "Name            : second\n",
            "Version         : 2.0-1\n",
            "Description     : Second package\n",
            "Installed Size  : 20 KiB\n",
        );
        let packages = parse_installed_info(output, &foreign);
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "first");
        assert_eq!(packages[0].description, "First package");
        assert_eq!(packages[0].installed_size, Some(10_240));
        assert!(packages[1].installed);
    }

    #[test]
    fn parses_binary_decimal_and_byte_sizes() {
        assert_eq!(parse_size("42 B"), Some(42));
        assert_eq!(parse_size("1.25 KiB"), Some(1280));
        assert_eq!(parse_size("2 MiB"), Some(2_097_152));
        assert_eq!(parse_size("1 GiB"), Some(1_073_741_824));
        assert_eq!(parse_size("1.5 MB"), Some(1_500_000));
        assert_eq!(parse_size("None"), None);
        assert_eq!(parse_size("not a size"), None);
        assert_eq!(parse_size("-1 MiB"), None);
    }
}
