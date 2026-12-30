//! Сборка приложений под целевые платформы.
//!
//! Общий сценарий: нормализуем запрос → извлекаем исходники → готовим
//! `app_config.json` и иконку → вызываем сборщик нужной платформы.
//!
//! * Android — пересборка встроенного APK-шаблона и подпись v2;
//! * Windows / Linux / macOS — дописывание ZIP-оверлея к раннеру (для
//!   Windows предварительно патчится таблица ресурсов с иконкой).

pub mod android;
pub mod linux;
pub mod macos;
pub mod windows;

use std::path::{Path, PathBuf};

use crate::config::{
    resolve_package_id, sanitize_version_name, slug_ascii, AppConfig, DEFAULT_VERSION_NAME,
};
use crate::error::{Result, WebifyError};
use crate::icon::{load_icon, IconRgba};
use crate::overlay::build_overlay_zip;
use crate::projects::save_project;
use crate::source::{self, ExtractedSource};
use crate::types::{BuildArtifact, BuildReport, BuildRequest, Platform, SourceKind};
use crate::update::write_update_manifest;

/// Общие данные для сборщиков одной платформы.
pub(crate) struct BuildContext<'a> {
    pub config: &'a AppConfig,
    pub config_json: &'a str,
    pub source: &'a ExtractedSource,
    pub icon: &'a IconRgba,
    pub output_dir: &'a Path,
    pub slug: &'a str,
}

/// Имя итогового файла (или `.app`-папки для macOS).
pub(crate) fn artifact_name(platform: Platform, slug: &str) -> String {
    match platform {
        Platform::Android => format!("{slug}.apk"),
        Platform::Windows => format!("{slug}.exe"),
        Platform::Linux => format!("{slug}-linux-x86_64"),
        Platform::MacOs => format!("{slug}.app"),
    }
}

/// Собирает приложения под все выбранные платформы.
///
/// `progress(этап, процент)` вызывается по ходу сборки (0–100). Ошибка
/// одной платформы прерывает всю сборку — уже записанные файлы остаются
/// на диске.
pub fn build_with_progress<F>(
    request: &BuildRequest,
    output_dir: &Path,
    mut progress: F,
) -> Result<BuildReport>
where
    F: FnMut(&str, u32),
{
    validate_request(request)?;
    if output_dir.as_os_str().is_empty() {
        return Err(WebifyError::invalid(
            "Не указана папка для сохранения результата",
        ));
    }
    std::fs::create_dir_all(output_dir).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать папку «{}»: {err}",
            output_dir.display()
        ))
    })?;

    progress("Подготовка исходников", 3);

    let mut config = config_from_request(request);
    config.normalize();

    let mut extracted = source::extract_with_options(
        request.source_kind,
        request.source.trim(),
        request.build_mode,
        &request.cache_dir,
    )?;
    // Плагины из `<output_dir>/.webify/plugins` внедряются в HTML-точку
    // входа до упаковки в APK/оверлей. Ошибки плагинов не валят сборку.
    let plugin_warnings = crate::plugins::inject_into_source(&mut extracted, output_dir);
    extracted.warnings.extend(plugin_warnings);
    config.source_kind = extracted.kind.as_str().to_string();
    config.launch_mode = extracted.launch_mode.clone();
    config.start_url = extracted.start_url.clone();
    config.entry = extracted.entry.clone();
    config.normalize();

    let config_json = config.to_json_pretty();
    let icon = load_icon(request.icon_path.as_deref())?;
    let slug = slug_ascii(&config.app_name);

    // Уникальные платформы в порядке запроса.
    let mut platforms: Vec<Platform> = Vec::new();
    for platform in &request.platforms {
        if !platforms.contains(platform) {
            platforms.push(*platform);
        }
    }
    // validate_request гарантирует непустой список.
    let total = platforms.len().max(1) as u32;

    let mut artifacts: Vec<BuildArtifact> = Vec::with_capacity(platforms.len());
    let mut warning_list: Vec<String> = extracted.warnings.clone();
    let mut overlay_zip: Option<Vec<u8>> = None;

    let ctx = BuildContext {
        config: &config,
        config_json: &config_json,
        source: &extracted,
        icon: &icon,
        output_dir,
        slug: &slug,
    };

    progress("Исходники готовы", 8);
    for (index, platform) in platforms.iter().enumerate() {
        let percent = 10 + (index as u32 * 80) / total;
        progress(&format!("Сборка: {}", platform.display_name()), percent);

        match platform {
            Platform::Android => android::build(&ctx)?,
            Platform::Windows | Platform::Linux | Platform::MacOs => {
                if overlay_zip.is_none() {
                    overlay_zip = Some(build_overlay_zip(
                        &config_json,
                        &extracted.files,
                        &icon,
                    )?);
                }
                let overlay = overlay_zip.as_deref().unwrap_or(&[]);
                match platform {
                    Platform::Windows => windows::build(&ctx, overlay)?,
                    Platform::Linux => linux::build(&ctx, overlay)?,
                    Platform::MacOs => macos::build(&ctx, overlay)?,
                    Platform::Android => unreachable!(),
                }
            }
        }

        let display_name = artifact_name(*platform, &slug);
        let path: PathBuf = output_dir.join(&display_name);
        let size_bytes = path_size(&path);
        artifacts.push(BuildArtifact {
            platform: *platform,
            path: path.to_string_lossy().into_owned(),
            size_bytes,
            display_name,
        });
    }

    // Если в запросе задана ссылка на манифест обновлений, кладём рядом
    // заготовку `webify-update.json` с именами файлов и их SHA-256.
    if !config.update.url.is_empty() {
        progress("Манифест обновлений", 95);
        write_update_manifest(output_dir, &config, &artifacts, &slug)?;
    }

    // Автосохранение проекта для обновлений в один клик: запись в
    // `.webify/projects/<package_id>.json` и копия иконки. Ошибка
    // сохранения не должна валить уже готовую сборку — только предупреждение.
    progress("Сохранение проекта", 98);
    let saved_request = normalized_request(request, &config, &platforms);
    if let Err(err) = save_project(output_dir, &saved_request, &artifacts, &icon) {
        warning_list.push(format!(
            "Не удалось сохранить проект в «Мои проекты»: {err}"
        ));
    }

    progress("Готово", 100);
    Ok(BuildReport {
        artifacts,
        warnings: warning_list,
        config_json,
    })
}

fn validate_request(request: &BuildRequest) -> Result<()> {
    if request.app_name.trim().is_empty() {
        return Err(WebifyError::invalid("Укажите название приложения"));
    }
    if request.platforms.is_empty() {
        return Err(WebifyError::invalid(
            "Выберите хотя бы одну платформу для сборки",
        ));
    }
    if request.source.trim().is_empty() {
        let message = match request.source_kind {
            SourceKind::Url => "Укажите ссылку на сайт, например https://example.com",
            SourceKind::Html => "Укажите путь к HTML-файлу или саму HTML-разметку",
            SourceKind::Zip => {
                "Укажите путь к ZIP-архиву с готовым статическим сайтом (index.html и ассеты)"
            }
            SourceKind::Folder => "Укажите путь к папке с готовым сайтом (index.html и ассеты)",
            SourceKind::GoogleAiStudio => {
                "Укажите путь к ZIP-архиву или папке с исходником Google AI Studio / Vite"
            }
        };
        return Err(WebifyError::invalid(message));
    }
    Ok(())
}

/// Собирает `AppConfig` из полей `BuildRequest` (до `normalize`).
fn config_from_request(request: &BuildRequest) -> AppConfig {
    let mut config = AppConfig::default();
    config.app_name = request.app_name.trim().to_string();
    // Пустой package id в запросе → уникальный случайный
    // `org.<slug>.<суффикс>`; явно заданный валидный не меняется.
    config.package_id = resolve_package_id(request.package_id.trim(), &config.app_name);
    config.version_name = if request.version_name.trim().is_empty() {
        DEFAULT_VERSION_NAME.to_string()
    } else {
        sanitize_version_name(&request.version_name)
    };
    config.version_code = request.version_code.max(1);

    config.theme_color = request.theme_color.clone();
    config.background_color = request.background_color.clone();
    // Пустые значения → normalize() подставит цвет темы и его тёмный вариант.
    config.status_bar_color = String::new();
    config.navigation_bar_color = String::new();

    config.fullscreen = request.fullscreen;
    config.allow_zoom = request.allow_zoom;
    config.pull_to_refresh = request.pull_to_refresh;
    config.allow_devtools = request.allow_devtools;
    config.pin_code = request.pin_code.clone();
    config.android.orientation = request.orientation.clone();
    config.update.url = request.update_url.clone();

    config.permissions.camera = request.camera;
    config.permissions.microphone = request.microphone;
    config.permissions.geolocation = request.geolocation;
    config.permissions.notifications = request.notifications;
    config.permissions.clipboard = true;
    config.permissions.downloads = true;

    if request.window_width > 0 {
        config.desktop.width = request.window_width;
    }
    if request.window_height > 0 {
        config.desktop.height = request.window_height;
    }
    config.desktop.resizable = request.window_resizable;
    config
}

/// Запрос для сохранения в «Мои проекты»: поля, которые нормализовало
/// ядро (package id, версия, цвета, обновления, окно), подставляются из
/// итогового `AppConfig`, а список платформ — без дублей.
fn normalized_request(
    request: &BuildRequest,
    config: &AppConfig,
    platforms: &[Platform],
) -> BuildRequest {
    let mut out = request.clone();
    out.app_name = config.app_name.clone();
    out.package_id = config.package_id.clone();
    out.source = request.source.trim().to_string();
    out.platforms = platforms.to_vec();
    out.theme_color = config.theme_color.clone();
    out.background_color = config.background_color.clone();
    out.version_name = config.version_name.clone();
    out.version_code = config.version_code;
    out.pin_code = config.pin_code.clone();
    out.orientation = config.android.orientation.clone();
    out.update_url = config.update.url.clone();
    out.window_width = config.desktop.width;
    out.window_height = config.desktop.height;
    out.window_resizable = config.desktop.resizable;
    out
}

/// Размер файла или суммарный размер всех файлов внутри папки (для `.app`).
fn path_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            total = total.saturating_add(path_size(&entry.path()));
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request() -> BuildRequest {
        BuildRequest {
            app_name: "Моё приложение".into(),
            package_id: String::new(),
            source_kind: SourceKind::Html,
            source: "<!doctype html><title>x</title><h1>Hi</h1>".into(),
            icon_path: None,
            platforms: vec![],
            theme_color: "#006A60".into(),
            background_color: "#F4FBF7".into(),
            version_name: "1.2.3".into(),
            version_code: 7,
            fullscreen: false,
            allow_zoom: false,
            pull_to_refresh: true,
            allow_devtools: false,
            pin_code: "1234".into(),
            orientation: "auto".into(),
            update_url: String::new(),
            build_mode: crate::types::BuildMode::default(),
            cache_dir: String::new(),
            camera: false,
            microphone: false,
            geolocation: false,
            notifications: false,
            window_width: 1024,
            window_height: 720,
            window_resizable: true,
        }
    }

    #[test]
    fn validates_request() {
        let mut req = sample_request();
        assert!(matches!(
            validate_request(&req),
            Err(WebifyError::InvalidInput(_))
        ));
        req.platforms = vec![Platform::Linux];
        assert!(validate_request(&req).is_ok());
        req.source.clear();
        assert!(validate_request(&req).is_err());
        req.source = "x".into();
        req.app_name = "  ".into();
        assert!(validate_request(&req).is_err());
    }

    #[test]
    fn config_from_request_normalizes() {
        let req = sample_request();
        let mut config = config_from_request(&req);
        config.normalize();
        assert_eq!(config.app_name, "Моё приложение");
        // Пустой package id получает уникальный суффикс; явный — сохраняется.
        assert!(
            config.package_id.starts_with("org.moeprilozhenie."),
            "неожиданный package id: {}",
            config.package_id
        );
        assert!(crate::config::is_valid_package_id(&config.package_id));
        let mut explicit = sample_request();
        explicit.package_id = "com.example.explicit".into();
        let mut explicit_config = config_from_request(&explicit);
        explicit_config.normalize();
        assert_eq!(explicit_config.package_id, "com.example.explicit");
        assert_eq!(config.version_name, "1.2.3");
        assert_eq!(config.version_code, 7);
        assert_eq!(config.theme_color, "#006A60");
        assert_eq!(config.status_bar_color, "#006A60");
        assert_eq!(config.pin_code, "1234");
        assert_eq!(config.android.orientation, "auto");
        assert_eq!(config.desktop.width, 1024);
        assert_eq!(config.desktop.height, 720);

        let mut rotated = sample_request();
        rotated.orientation = "Landscape".into();
        let mut config = config_from_request(&rotated);
        config.normalize();
        assert_eq!(config.android.orientation, "landscape");

        let mut with_updates = sample_request();
        with_updates.update_url = "example.com/webify-update.json".into();
        let mut config = config_from_request(&with_updates);
        config.normalize();
        assert_eq!(config.update.url, "https://example.com/webify-update.json");
    }

    #[test]
    fn artifact_names() {
        assert_eq!(artifact_name(Platform::Android, "App"), "App.apk");
        assert_eq!(artifact_name(Platform::Windows, "App"), "App.exe");
        assert_eq!(artifact_name(Platform::Linux, "App"), "App-linux-x86_64");
        assert_eq!(artifact_name(Platform::MacOs, "App"), "App.app");
    }
}
