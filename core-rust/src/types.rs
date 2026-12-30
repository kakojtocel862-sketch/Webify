//! Общие типы, которые видят и Rust-код, и Kotlin через UniFFI.

use serde::{Deserialize, Serialize};

/// Откуда берётся приложение.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum SourceKind {
    /// Ссылка на сайт (режим «обёртки» с открытием внешнего URL).
    Url,
    /// Одиночный HTML-файл или строка с HTML-разметкой.
    Html,
    /// Обычный ZIP-архив с готовым статическим сайтом (index.html, JS/CSS).
    /// Не требует Node.js и не запускает сборщик.
    Zip,
    /// Папка с готовой сборкой (index.html + ассеты).
    Folder,
    /// Исходный проект Google AI Studio / Vite. Требует Node.js и npm:
    /// если готового dist/ нет, проект собирается через `npm install` и Vite.
    GoogleAiStudio,
}

impl SourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceKind::Url => "url",
            SourceKind::Html => "html",
            SourceKind::Zip => "zip",
            SourceKind::Folder => "folder",
            SourceKind::GoogleAiStudio => "google_ai_studio",
        }
    }

    pub fn from_str_loose(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().replace(' ', "_").as_str() {
            "url" | "link" | "website" | "site" => Some(SourceKind::Url),
            "html" | "htm" | "file" => Some(SourceKind::Html),
            "zip" | "archive" => Some(SourceKind::Zip),
            "folder" | "dir" | "directory" | "dist" => Some(SourceKind::Folder),
            "google_ai_studio"
            | "google-ai-studio"
            | "googleaistudio"
            | "ai_studio"
            | "ai-studio"
            | "aistudio"
            | "google_ai_studio_zip"
            | "google-ai-studio-zip" => Some(SourceKind::GoogleAiStudio),
            _ => None,
        }
    }
}

/// Способ сборки исходных Vite/AI Studio проектов, когда npm недоступен.
/// Оставлен для совместимости UniFFI/сохранённых проектов; для
/// `SourceKind::GoogleAiStudio` больше не используется — такие проекты
/// собираются только через Node.js/npm (или берётся готовый dist/).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum BuildMode {
    /// По умолчанию: TypeScript/JSX компилируется на Rust (oxc), а npm-пакеты
    /// и Tailwind заранее скачиваются в `www/` и кешируются на диске.
    RustOffline,
    /// Прежний онлайн-рантайм: Babel standalone в WebView + esm.sh.
    BabelOnline,
}

impl Default for BuildMode {
    fn default() -> Self {
        BuildMode::RustOffline
    }
}

impl BuildMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            BuildMode::RustOffline => "rust_offline",
            BuildMode::BabelOnline => "babel_online",
        }
    }

    pub fn from_str_loose(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "rust" | "rust_offline" | "rust-offline" | "rustoffline" | "offline" | "oxc" => {
                Some(BuildMode::RustOffline)
            }
            "babel" | "babel_online" | "babel-online" | "babelonline" | "online" => {
                Some(BuildMode::BabelOnline)
            }
            _ => None,
        }
    }
}

/// Целевые платформы сборки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum Platform {
    Android,
    Windows,
    Linux,
    MacOs,
}

impl Platform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Platform::Android => "android",
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::MacOs => "macos",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Platform::Android => "Android",
            Platform::Windows => "Windows",
            Platform::Linux => "Linux",
            Platform::MacOs => "macOS",
        }
    }
}

/// Запрос на сборку приложения. Все поля простые (String/bool/u32/Vec),
/// чтобы тип без изменений экспортировался через UniFFI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BuildRequest {
    pub app_name: String,
    pub package_id: String,
    pub source_kind: SourceKind,
    pub source: String,
    pub icon_path: Option<String>,
    pub platforms: Vec<Platform>,
    pub theme_color: String,
    pub background_color: String,
    pub version_name: String,
    pub version_code: u32,
    pub fullscreen: bool,
    pub allow_zoom: bool,
    pub pull_to_refresh: bool,
    pub allow_devtools: bool,
    pub pin_code: String,
    /// Ориентация Android-приложения: `auto`, `portrait` или `landscape`.
    #[serde(default)]
    pub orientation: String,
    /// Ссылка на JSON-манифест обновлений собранного приложения.
    /// Пустая строка — проверка обновлений выключена.
    #[serde(default)]
    pub update_url: String,
    /// Устаревшее поле для совместимости API/сохранённых проектов.
    /// В пайплайне не используется: ZIP/папка всегда статические, а
    /// `GoogleAiStudio` собирается только через Node.js/npm (или готовая dist/).
    #[serde(default)]
    pub build_mode: BuildMode,
    /// Папка кеша и временных файлов сборки (пусто — системный temp).
    #[serde(default)]
    pub cache_dir: String,
    pub camera: bool,
    pub microphone: bool,
    pub geolocation: bool,
    pub notifications: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub window_resizable: bool,
}

/// Один собранный артефакт.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BuildArtifact {
    pub platform: Platform,
    /// Путь к файлу (или к `.app`-папке для macOS) на диске.
    pub path: String,
    pub size_bytes: u64,
    /// Имя для показа пользователю: «Моё приложение.apk» и т.п.
    pub display_name: String,
}

/// Итог сборки.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BuildReport {
    pub artifacts: Vec<BuildArtifact>,
    pub warnings: Vec<String>,
    /// Итоговый `app_config.json` — пригодится для отладки и логов.
    pub config_json: String,
}
