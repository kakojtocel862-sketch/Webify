//! Webify для десктопа (Tauri v2).
//!
//! Окно загружает статический интерфейс `ui/index.html` (Material 3
//! Expressive, без сборщика). Команды вызывают `webify-core` напрямую и
//! присылают прогресс сборки событием `webify-progress`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use webify_core::ffi::{app_version, new_build_request, templates_status};
use webify_core::{build_with_progress, BuildReport, BuildRequest, TemplateStatus};

/// Сведения о ядре и окружении для стартового экрана.
#[derive(Debug, Clone, Serialize)]
struct CoreInfo {
    version: String,
    templates: TemplateStatus,
    default_output_dir: String,
    os: String,
}

/// Полезная нагрузка события `webify-progress`.
#[derive(Debug, Clone, Serialize)]
struct ProgressPayload {
    stage: String,
    percent: u32,
}

/// Папка результатов по умолчанию: `<Загрузки>/Webify` (с запасными
/// вариантами, если системный каталог загрузок недоступен).
fn resolve_output_dir(app: &AppHandle) -> PathBuf {
    let path = app.path();
    let base = path
        .download_dir()
        .or_else(|_| path.document_dir())
        .or_else(|_| path.home_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("Webify");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Версия ядра, встроенные шаблоны, папка результатов и ОС.
#[tauri::command]
async fn core_info(app: AppHandle) -> CoreInfo {
    CoreInfo {
        version: app_version(),
        templates: templates_status(),
        default_output_dir: resolve_output_dir(&app).to_string_lossy().into_owned(),
        os: std::env::consts::OS.to_string(),
    }
}

/// Запрос со значениями по умолчанию (package id и версия — из названия).
#[tauri::command]
async fn default_request(app_name: String) -> BuildRequest {
    new_build_request(app_name)
}

/// Папка результатов по умолчанию (строка для интерфейса).
#[tauri::command]
async fn default_output_dir(app: AppHandle) -> String {
    resolve_output_dir(&app).to_string_lossy().into_owned()
}

/// Системный диалог выбора одного файла: `zip`, `html` или `icon`.
///
/// Вызывается из `async fn`, то есть не в главном потоке — блокирующий
/// диалог не мешает циклу событий окна.
#[tauri::command]
async fn pick_source_file(app: AppHandle, kind: String) -> Option<String> {
    let dialog = app.dialog().file();
    let dialog = match kind.as_str() {
        "zip" => dialog
            .set_title("Выберите ZIP-архив (экспорт Google AI Studio или сборка сайта)")
            .add_filter("ZIP-архив", &["zip"]),
        "html" => dialog
            .set_title("Выберите HTML-страницу")
            .add_filter("HTML-страница", &["html", "htm"]),
        "icon" => dialog
            .set_title("Выберите иконку приложения")
            .add_filter(
                "Изображение",
                &["png", "jpg", "jpeg", "webp", "ico", "bmp", "gif"],
            ),
        _ => dialog.set_title("Выберите файл"),
    };

    dialog
        .blocking_pick_file()
        .and_then(|file| file.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Системный диалог выбора папки (источник «Папка» и папка результатов).
#[tauri::command]
async fn pick_directory(app: AppHandle, title: Option<String>) -> Option<String> {
    let dialog = app.dialog().file();
    let dialog = match title {
        Some(title) if !title.trim().is_empty() => dialog.set_title(title),
        _ => dialog.set_title("Выберите папку"),
    };

    dialog
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Собирает приложения под выбранные платформы в `output_dir`.
///
/// Прогресс уходит в интерфейс событиями `webify-progress`:
/// `{ stage: String, percent: number }`. Ошибка возвращается строкой.
#[tauri::command]
async fn build_app(
    app: AppHandle,
    request: BuildRequest,
    output_dir: String,
) -> Result<BuildReport, String> {
    let output = Path::new(output_dir.trim());
    if output.as_os_str().is_empty() {
        return Err("Не указана папка для сохранения результата".to_string());
    }

    build_with_progress(&request, output, |stage, percent| {
        let _ = app.emit(
            "webify-progress",
            ProgressPayload {
                stage: stage.to_string(),
                percent,
            },
        );
    })
    .map_err(|err| err.to_string())
}

/// Открывает папку в системном файловом менеджере. Если передан файл —
/// открывается папка, в которой он лежит.
#[tauri::command]
async fn open_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Пустой путь".to_string());
    }
    if !target.exists() {
        return Err(format!("Путь не существует: {}", target.display()));
    }
    let directory = if target.is_file() {
        target.parent().unwrap_or(target.as_path()).to_path_buf()
    } else {
        target.clone()
    };

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut cmd = std::process::Command::new("explorer");
        cmd.arg(&directory);
        cmd
    };

    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = std::process::Command::new("open");
        cmd.arg(&directory);
        cmd
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(&directory);
        cmd
    };

    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Не удалось открыть «{}»: {err}", directory.display()))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            core_info,
            default_request,
            default_output_dir,
            pick_source_file,
            pick_directory,
            build_app,
            open_path,
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить Webify");
}
