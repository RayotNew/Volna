//! Настройки приложения: сохранение в JSON и расширяемая модель.
//!
//! Новые параметры добавляются полем в `Settings` с `#[serde(default)]` —
//! старые файлы настроек продолжат загружаться без миграции. Неизвестные поля
//! из более новых версий сохраняются в `extra` и не теряются при сохранении.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const SETTINGS_VERSION: u32 = 1;

/// Язык интерфейса.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Russian,
    English,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::Russian, Language::English];

    pub fn label(self) -> &'static str {
        match self {
            Language::Russian => "Русский",
            Language::English => "English",
        }
    }

}

/// Тема оформления.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 2] = [ThemeMode::Dark, ThemeMode::Light];

    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (ThemeMode::Dark, Language::Russian) => "Тёмная",
            (ThemeMode::Light, Language::Russian) => "Светлая",
            (ThemeMode::Dark, Language::English) => "Dark",
            (ThemeMode::Light, Language::English) => "Light",
        }
    }
}

/// Разделы окна настроек. Для добавления нового раздела достаточно дополнить
/// перечисление и добавить ветку отрисовки в `SettingsState::show`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Playback,
    Advanced,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 3] = [
        SettingsSection::Appearance,
        SettingsSection::Playback,
        SettingsSection::Advanced,
    ];

    pub fn title(self, lang: Language) -> &'static str {
        match (self, lang) {
            (SettingsSection::Appearance, Language::Russian) => "Внешний вид",
            (SettingsSection::Appearance, Language::English) => "Appearance",
            (SettingsSection::Playback, Language::Russian) => "Воспроизведение",
            (SettingsSection::Playback, Language::English) => "Playback",
            (SettingsSection::Advanced, Language::Russian) => "Дополнительно",
            (SettingsSection::Advanced, Language::English) => "Advanced",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub language: Language,
    pub theme: ThemeMode,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: Language::Russian,
            theme: ThemeMode::Dark,
            extra: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// `%APPDATA%\Volna\settings.json` (на Unix — `$HOME/Volna/settings.json`).
    pub fn path() -> PathBuf {
        let dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(std::env::temp_dir);
        dir.join("Volna").join("settings.json")
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| Self::default()),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        if let Some(parent) = Self::path().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), text);
        }
    }
}
