//! UniFFI-обёртки для Android-приложения (Kotlin).
//!
//! Kotlin-биндинги генерируются из cdylib командой
//! `uniffi-bindgen generate --library libwebify_core.so --language kotlin`.

use std::path::Path;

use crate::builder::build_with_progress;
use crate::config::AppConfig;
use crate::error::{Result, WebifyError};
use crate::plugins::{self, PluginInfo};
use crate::projects::{self, SavedProject};
use crate::templates::{self, TemplateStatus};
use crate::types::{BuildMode, BuildReport, BuildRequest, Platform, SourceKind};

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
/// package id генерируется уникальным (`org.<slug>.<случайный
/// суффикс>`), версия — `1.0.0`, включены все платформы, тема —
/// фирменный `#006A60`, окно 1280×800.
///
/// Случайный суффикс защищает от коллизий: два новых приложения с
/// одинаковым названием получают разные package id и разные ключи подписи.
#[uniffi::export]
pub fn new_build_request(app_name: String) -> BuildRequest {
    let mut config = AppConfig::default();
    let trimmed = app_name.trim();
    if !trimmed.is_empty() {
        config.app_name = trimmed.to_string();
    }
    // AppConfig::default() хранит валидный DEFAULT_PACKAGE_ID, поэтому
    // уникальный id для нового проекта генерируем явно.
    config.package_id = crate::config::generate_package_id(&config.app_name);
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
        build_mode: BuildMode::default(),
        cache_dir: String::new(),
        camera: config.permissions.camera,
        microphone: config.permissions.microphone,
        geolocation: config.permissions.geolocation,
        notifications: config.permissions.notifications,
        window_width: config.desktop.width,
        window_height: config.desktop.height,
        window_resizable: config.desktop.resizable,
    }
}

/// Настраивает мобильную среду Node.js для сборки проектов Google AI Studio
/// на Android: путь к лаунчеру Node.js Mobile, `npm-cli.js`, JS-драйверу
/// сборки Vite, Intl-полифиллу и бинарю esbuild для текущего ABI.
///
/// На десктопе не требуется: там используется системный или портативный
/// Node.js (`WEBIFY_NPM` / `PATH`).
#[uniffi::export]
pub fn configure_node_runtime(
    node_bin: String,
    npm_cli: String,
    build_driver: String,
    intl_shim: String,
    esbuild_bin: String,
) -> Result<()> {
    crate::node_runtime::configure(
        node_bin,
        npm_cli,
        build_driver,
        intl_shim,
        esbuild_bin,
    )
    .map_err(|err| WebifyError::invalid(err))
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

/// Список сохранённых проектов в `storage_dir` (обычно та же папка
/// результатов, где лежат ключи подписи). Отсортирован по свежести.
#[uniffi::export]
pub fn list_saved_projects(storage_dir: String) -> Vec<SavedProject> {
    projects::list_saved_projects(Path::new(&storage_dir))
}

/// Запрос на обновление сохранённого проекта: `version_code + 1` и
/// патч-версия `version_name` (`1.0.0 → 1.0.1`).
#[uniffi::export]
pub fn prepare_update_request(project: SavedProject) -> BuildRequest {
    projects::prepare_update_request(&project)
}

/// Удаляет сохранённый проект; `delete_keys` — вместе с ключами подписи.
#[uniffi::export]
pub fn delete_saved_project(
    storage_dir: String,
    package_id: String,
    delete_keys: bool,
) -> Result<()> {
    projects::delete_saved_project(Path::new(&storage_dir), &package_id, delete_keys)
}

/// Упаковывает проект, иконку и ключи подписи в `.webify-proj` (ZIP).
/// Возвращает путь к созданному файлу бандла.
#[uniffi::export]
pub fn export_project_bundle(
    storage_dir: String,
    package_id: String,
    bundle_path: String,
) -> Result<String> {
    let target = bundle_path.trim();
    if target.is_empty() {
        return Err(WebifyError::invalid("Не указан файл для экспорта проекта"));
    }
    projects::export_project_bundle(Path::new(&storage_dir), &package_id, Path::new(target))
}

/// Импортирует `.webify-proj` в `storage_dir` и возвращает проект.
#[uniffi::export]
pub fn import_project_bundle(storage_dir: String, bundle_path: String) -> Result<SavedProject> {
    let source = bundle_path.trim();
    if source.is_empty() {
        return Err(WebifyError::invalid("Не указан файл бандла проекта"));
    }
    projects::import_project_bundle(Path::new(&storage_dir), Path::new(source))
}


/// Список плагинов Webify: встроенные (`ai-studio-fixer`, `eruda-devtools`)
/// и установленные пользователем из `<storage_dir>/.webify/plugins`.
#[uniffi::export]
pub fn list_plugins(storage_dir: String) -> Vec<PluginInfo> {
    let dir = storage_dir.trim();
    if dir.is_empty() {
        return Vec::new();
    }
    plugins::list_plugins(Path::new(dir))
}

/// Устанавливает ZIP-плагин (с `plugin.json`) в `<storage_dir>/.webify/plugins`.
#[uniffi::export]
pub fn install_plugin_zip(storage_dir: String, zip_path: String) -> Result<PluginInfo> {
    let storage = storage_dir.trim();
    let source = zip_path.trim();
    if storage.is_empty() {
        return Err(WebifyError::invalid("Не указана папка хранилища плагинов"));
    }
    if source.is_empty() {
        return Err(WebifyError::invalid("Не указан ZIP-файл плагина"));
    }
    plugins::install_plugin_zip(Path::new(storage), Path::new(source))
}

/// Включает или выключает установленный плагин.
#[uniffi::export]
pub fn set_plugin_enabled(
    storage_dir: String,
    plugin_id: String,
    enabled: bool,
) -> Result<PluginInfo> {
    let storage = storage_dir.trim();
    if storage.is_empty() {
        return Err(WebifyError::invalid("Не указана папка хранилища плагинов"));
    }
    plugins::set_plugin_enabled(Path::new(storage), &plugin_id, enabled)
}

/// Удаляет пользовательский плагин (встроенные плагины удалить нельзя).
#[uniffi::export]
pub fn remove_plugin(storage_dir: String, plugin_id: String) -> Result<()> {
    let storage = storage_dir.trim();
    if storage.is_empty() {
        return Err(WebifyError::invalid("Не указана папка хранилища плагинов"));
    }
    plugins::remove_plugin(Path::new(storage), &plugin_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::is_valid_package_id;

    #[test]
    fn new_build_request_gets_unique_package_id() {
        let a = new_build_request("My App".into());
        let b = new_build_request("My App".into());
        assert_eq!(a.app_name, "My App");
        assert!(a.package_id.starts_with("org.myapp."));
        assert!(is_valid_package_id(&a.package_id), "{}", a.package_id);
        assert!(is_valid_package_id(&b.package_id), "{}", b.package_id);
        assert_ne!(a.package_id, b.package_id);
        assert_eq!(a.version_name, "1.0.0");
        assert_eq!(a.version_code, 1);
    }
}
