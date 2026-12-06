use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageSource {
    Official,
    Aur,
    Flatpak,
    Local,
}

impl PackageSource {
    pub const ALL: [Self; 4] = [Self::Official, Self::Aur, Self::Flatpak, Self::Local];

    pub fn localization_key(self) -> &'static str {
        match self {
            Self::Official => "source.official",
            Self::Aur => "source.aur",
            Self::Flatpak => "source.flatpak",
            Self::Local => "source.local",
        }
    }
}

impl fmt::Display for PackageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Official => "official",
            Self::Aur => "aur",
            Self::Flatpak => "flatpak",
            Self::Local => "local",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub description: String,
    pub version: String,
    pub source: PackageSource,
    pub repository: String,
    pub architecture: Option<String>,
    pub download_size: Option<u64>,
    pub installed_size: Option<u64>,
    pub dependencies: Vec<String>,
    pub optional_dependencies: Vec<String>,
    pub installed: bool,
    /// Flatpak application ID or a local package path when one is needed.
    pub reference: Option<String>,
}

impl Package {
    pub fn new(name: impl Into<String>, source: PackageSource) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            version: String::new(),
            source,
            repository: String::new(),
            architecture: None,
            download_size: None,
            installed_size: None,
            dependencies: Vec::new(),
            optional_dependencies: Vec::new(),
            installed: false,
            reference: None,
        }
    }

    pub fn selection_key(&self) -> String {
        match self.source {
            PackageSource::Flatpak => format!(
                "flatpak:{}",
                self.reference.as_deref().unwrap_or(&self.name)
            ),
            PackageSource::Local => {
                format!("local:{}", self.reference.as_deref().unwrap_or(&self.name))
            }
            _ => format!("{}:{}", self.source, self.name),
        }
    }

    pub fn command_reference(&self) -> &str {
        self.reference.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub source: PackageSource,
}

pub fn format_size(bytes: Option<u64>) -> Option<String> {
    bytes.map(|size| {
        const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
        let mut value = size as f64;
        let mut unit = 0;
        while value >= 1024.0 && unit < UNITS.len() - 1 {
            value /= 1024.0;
            unit += 1;
        }
        if unit == 0 {
            format!("{} {}", size, UNITS[unit])
        } else {
            format!("{value:.1} {}", UNITS[unit])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_keys_keep_sources_and_flatpak_ids_distinct() {
        let mut official = Package::new("demo", PackageSource::Official);
        let aur = Package::new("demo", PackageSource::Aur);
        assert_ne!(official.selection_key(), aur.selection_key());
        official.reference = Some("ignored".into());
        assert_eq!(official.selection_key(), "official:demo");
    }

    #[test]
    fn formats_binary_sizes() {
        assert_eq!(format_size(Some(512)).as_deref(), Some("512 B"));
        assert_eq!(format_size(Some(1536)).as_deref(), Some("1.5 KiB"));
        assert_eq!(format_size(None), None);
    }
}
