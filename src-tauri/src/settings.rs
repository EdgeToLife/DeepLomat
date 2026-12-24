//! Настройки: settings.json в папке приложения. Ключей здесь нет, они в `keys`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::provider::Provider;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Кто переводит.
    pub provider: Provider,
    /// Выбранные модели. Нет записи — берём модель по умолчанию.
    pub models: BTreeMap<Provider, String>,
    /// Для кого уже есть ключ.
    pub connected: BTreeSet<Provider>,
    pub ollama_url: String,
    /// С какого языка: код или "auto".
    pub from: String,
    /// На какой язык.
    pub to: String,
    /// На какой язык, если текст уже на `to`.
    pub second: String,
    /// Горячая клавиша. По умолчанию без Win и Shift: они часто заняты системой и раскладкой.
    pub hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::default(),
            models: BTreeMap::new(),
            connected: BTreeSet::new(),
            ollama_url: Provider::Ollama.default_base().into(),
            from: "auto".into(),
            to: "ru".into(),
            second: "en".into(),
            hotkey: "Ctrl+Alt+KeyD".into(),
        }
    }
}

impl Settings {
    /// Нет файла или он испорчен — начинаем с настроек по умолчанию.
    pub fn load(file: &Path) -> Self {
        let text = fs::read_to_string(file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // Через временный файл, чтобы внезапно погасший свет не оставил половину настроек.
        let draft = file.with_extension("tmp");
        fs::write(&draft, serde_json::to_string_pretty(self)?)?;
        fs::rename(draft, file)
    }

    pub fn model(&self, provider: Provider) -> &str {
        self.models
            .get(&provider)
            .map_or(provider.default_model(), String::as_str)
    }

    pub fn base(&self, provider: Provider) -> &str {
        match provider {
            Provider::Ollama => self.ollama_url.trim().trim_end_matches('/'),
            _ => provider.default_base(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("deeplomat-test-{}", std::process::id()));
        let file = folder.join("settings.json");
        assert_eq!(Settings::load(&file), Settings::default());

        let mut settings = Settings {
            provider: Provider::Ollama,
            ..Settings::default()
        };
        settings
            .models
            .insert(Provider::Ollama, "gemma4:e4b".into());
        settings.save(&file).unwrap();
        assert_eq!(Settings::load(&file), settings);

        // Файл от старой версии: чего в нём нет, берётся по умолчанию.
        fs::write(&file, r#"{ "to": "uk" }"#).unwrap();
        assert_eq!(
            Settings::load(&file),
            Settings {
                to: "uk".into(),
                ..Settings::default()
            }
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
