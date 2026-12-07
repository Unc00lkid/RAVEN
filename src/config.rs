use crate::errors::RavenError;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    English,
    Russian,
}

impl Language {
    pub fn from_system_locale() -> Self {
        if sys_locale::get_locale().is_some_and(|locale| locale.to_lowercase().starts_with("ru")) {
            Self::Russian
        } else {
            Self::English
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::English => Self::Russian,
            Self::Russian => Self::English,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Monochrome,
    Light,
    Adaptive,
}

impl Theme {
    pub fn next(self) -> Self {
        match self {
            Self::Monochrome => Self::Light,
            Self::Light => Self::Adaptive,
            Self::Adaptive => Self::Monochrome,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub language: Language,
    pub theme: Theme,
    pub mouse_support: bool,
    pub search_delay_ms: u64,
    pub results_per_page: usize,
    pub cache_warning_threshold_gb: u64,
    pub aur_helper_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::from_system_locale(),
            theme: Theme::Monochrome,
            mouse_support: true,
            search_delay_ms: 300,
            results_per_page: 20,
            cache_warning_threshold_gb: 5,
            aur_helper_path: "yay".to_owned(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(path).join("raven/config.toml");
        }
        let home = env::var_os("HOME").unwrap_or_else(|| ".".into());
        PathBuf::from(home).join(".config/raven/config.toml")
    }

    pub fn load() -> Result<Self, RavenError> {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Result<Self, RavenError> {
        if !path.exists() {
            let config = Self::default();
            config.save_to(path)?;
            return Ok(config);
        }
        let content = fs::read_to_string(path)?;
        let config: Self = toml::from_str(&content)
            .map_err(|error| RavenError::Configuration(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn save(&self) -> Result<(), RavenError> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), RavenError> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)
            .map_err(|error| RavenError::Configuration(error.to_string()))?;
        // Atomic replacement prevents a partial configuration after an interrupted write.
        let temporary = path.with_extension("toml.tmp");
        fs::write(&temporary, content)?;
        fs::rename(temporary, path)?;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), RavenError> {
        if !(100..=2_000).contains(&self.search_delay_ms) {
            return Err(RavenError::Configuration(
                "search_delay_ms must be between 100 and 2000".into(),
            ));
        }
        if !(5..=100).contains(&self.results_per_page) {
            return Err(RavenError::Configuration(
                "results_per_page must be between 5 and 100".into(),
            ));
        }
        if !(1..=100).contains(&self.cache_warning_threshold_gb) {
            return Err(RavenError::Configuration(
                "cache_warning_threshold_gb must be between 1 and 100".into(),
            ));
        }
        if self.aur_helper_path.trim().is_empty() {
            return Err(RavenError::Configuration(
                "aur_helper_path cannot be empty".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_round_trips_configuration() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/config.toml");
        let mut config = Config::load_from(&path).unwrap();
        assert!(path.exists());
        config.language = Language::Russian;
        config.search_delay_ms = 450;
        config.save_to(&path).unwrap();
        let loaded = Config::load_from(&path).unwrap();
        assert_eq!(loaded.language, Language::Russian);
        assert_eq!(loaded.search_delay_ms, 450);
    }

    #[test]
    fn preserves_unknown_future_fields_when_loading() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        fs::write(&path, "language = \"english\"\nfuture_option = true\n").unwrap();
        assert!(Config::load_from(&path).is_ok());
    }

    #[test]
    fn rejects_invalid_values() {
        let mut config = Config {
            search_delay_ms: 10,
            ..Config::default()
        };
        assert!(config.validate().is_err());
        config.search_delay_ms = 300;
        config.aur_helper_path.clear();
        assert!(config.validate().is_err());
    }

    #[test]
    fn adaptive_mode_is_saved_as_a_mode_and_theme_cycles() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let config = Config {
            theme: Theme::Adaptive,
            ..Config::default()
        };
        config.save_to(&path).unwrap();
        assert_eq!(Config::load_from(&path).unwrap().theme, Theme::Adaptive);
        assert_eq!(Theme::Monochrome.next(), Theme::Light);
        assert_eq!(Theme::Light.next(), Theme::Adaptive);
        assert_eq!(Theme::Adaptive.next(), Theme::Monochrome);
    }

    #[test]
    fn language_toggle_is_reversible() {
        assert_eq!(Language::English.toggle(), Language::Russian);
        assert_eq!(Language::English.toggle().toggle(), Language::English);
    }
}
