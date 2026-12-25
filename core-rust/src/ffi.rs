//! UniFFI-обёртки для Android-приложения (Kotlin).
//!
//! Kotlin-биндинги генерируются из cdylib командой
//! `uniffi-bindgen generate --library libwebify_core.so --language kotlin`.

use std::path::Path;

use crate::builder::build_with_progress;
use crate::config::AppConfig;
use crate::error::{Result, WebifyError};
use crate::templates::{self, TemplateStatus};
use crate::types::{BuildReport, BuildRequest, Platform, SourceKind};

/// Версия ядра (`webify-core`).
#[uniffi::export]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Какие платформенные шаблоны встроены в эту сборку ядра.
#[uniffi::export]
pub fn templates_status() -> TemplateStatus {
    templates::templates_status()
}

/// Создаёт `BuildRequest`, заполненный значениями по умолчанию:
/// package id и version подставляются из имени приложения, включены все
/// платформы, тема — фирменный `#006A60`, окно 1280×800.
#[uniffi::export]
pub fn new_build_request(app_name: String) -> BuildRequest {
    let mut config = AppConfig::default();
    let trimmed = app_name.trim();
    if !trimmed.is_empty() {
        config.app_name = trimmed.to_string();
    }
    config.normalize();

    BuildRequest {
        app_name: config.app_name,
        package_id: config.package_id,
        source_kind: SourceKind::Url,
        source: String::new(),
        icon_path: None,
        platforms: vec![
            Platform::Android,
            Platform::Windows,
            Platform::Linux,
            Platform::MacOs,
        ],
        theme_color: config.theme_color,
        background_color: config.background_color,
        version_name: config.version_name,
        version_code: config.version_code,
        fullscreen: config.fullscreen,
        allow_zoom: config.allow_zoom,
        pull_to_refresh: config.pull_to_refresh,
        allow_devtools: config.allow_devtools,
        pin_code: config.pin_code,
        orientation: config.android.orientation,
        update_url: config.update.url,
        camera: config.permissions.camera,
        microphone: config.permissions.microphone,
        geolocation: config.permissions.geolocation,
        notifications: config.permissions.notifications,
        window_width: config.desktop.width,
        window_height: config.desktop.height,
        window_resizable: config.desktop.resizable,
    }
}

/// Собирает приложения под выбранные платформы в `output_dir`.
///
/// Возвращает список артефактов и итоговый `app_config.json`.
#[uniffi::export]
pub fn build_app(request: BuildRequest, output_dir: String) -> Result<BuildReport> {
    if output_dir.trim().is_empty() {
        return Err(WebifyError::invalid(
            "Не указана папка для сохранения результата",
        ));
    }
    build_with_progress(&request, Path::new(&output_dir), |_, _| {})
}
