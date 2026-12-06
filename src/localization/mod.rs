use crate::config::Language;
use crate::errors::RavenError;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Localization {
    messages: BTreeMap<String, String>,
}

impl Localization {
    pub fn new(language: Language) -> Result<Self, RavenError> {
        let source = match language {
            Language::English => include_str!("en.toml"),
            Language::Russian => include_str!("ru.toml"),
        };
        let messages =
            toml::from_str(source).map_err(|error| RavenError::Localization(error.to_string()))?;
        Ok(Self { messages })
    }

    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        self.messages.get(key).map_or(key, String::as_str)
    }

    pub fn replace(&self, key: &str, values: &[(&str, &str)]) -> String {
        let mut message = self.text(key).to_owned();
        for (name, value) in values {
            message = message.replace(&format!("{{{name}}}"), value);
        }
        message
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_identical_keys() {
        let en = Localization::new(Language::English).unwrap();
        let ru = Localization::new(Language::Russian).unwrap();
        assert_eq!(
            en.messages.keys().collect::<Vec<_>>(),
            ru.messages.keys().collect::<Vec<_>>()
        );
    }

    #[test]
    fn interpolation_replaces_all_placeholders() {
        let i18n = Localization::new(Language::English).unwrap();
        let text = i18n.replace("status.selected_count", &[("count", "3")]);
        assert_eq!(text, "3 selected");
    }

    #[test]
    fn russian_text_is_loaded() {
        let i18n = Localization::new(Language::Russian).unwrap();
        assert_eq!(i18n.text("menu.install"), "Установить пакеты");
    }
}
