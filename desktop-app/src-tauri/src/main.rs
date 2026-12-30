//! Webify для десктопа (Tauri v2).
//!
//! Окно загружает статический интерфейс `ui/index.html` (Material 3
//! Expressive, без сборщика). Команды вызывают `webify-core` напрямую и
//! присылают прогресс сборки событием `webify-progress`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod node_manager;

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use webify_core::ffi::{
    app_version, delete_saved_project, export_project_bundle, import_project_bundle,
    list_saved_projects, new_build_request, prepare_update_request, templates_status,
};
use webify_core::plugins::{self, PluginInfo};
use webify_core::{build_with_progress, BuildReport, BuildRequest, SavedProject, TemplateStatus};

/// Сведения о ядре и окружении для стартового экрана.
#[derive(Debug, Clone, Serialize)]
struct CoreInfo {
    version: String,
    templates: TemplateStatus,
    default_output_dir: String,
    cache_dir: String,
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
        cache_dir: node_manager::cache_dir(&app).to_string_lossy().into_owned(),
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

/// Системный диалог выбора одного файла: `zip`, `ai_studio`, `html`, `icon` или `plugin`.
///
/// Вызывается из `async fn`, то есть не в главном потоке — блокирующий
/// диалог не мешает циклу событий окна.
#[tauri::command]
async fn pick_source_file(app: AppHandle, kind: String) -> Option<String> {
    let dialog = app.dialog().file();
    let dialog = match kind.as_str() {
        "zip" => dialog
            .set_title("Выберите ZIP-архив со статическим сайтом")
            .add_filter("ZIP-архив", &["zip"]),
        "ai_studio" => dialog
            .set_title("Выберите ZIP-архив проекта Google AI Studio / Vite")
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
        "plugin" => dialog
            .set_title("Выберите ZIP-архив плагина (plugin.json)")
            .add_filter("ZIP-плагин", &["zip"]),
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
    mut request: BuildRequest,
    output_dir: String,
) -> Result<BuildReport, String> {
    let output = Path::new(output_dir.trim());
    if output.as_os_str().is_empty() {
        return Err("Не указана папка для сохранения результата".to_string());
    }
    if request.cache_dir.trim().is_empty() {
        request.cache_dir = node_manager::cache_dir(&app).to_string_lossy().into_owned();
    }

    // Портативный Node.js из ~/.webify/runtime/node имеет приоритет над
    // системным: он гарантированно совместим с npm-сборкой Vite. Если его
    // нет, ядро использует системный node/npm из PATH.
    let env_backup = node_manager::apply_build_env(&app);
    let result = build_with_progress(&request, output, |stage, percent| {
        let _ = app.emit(
            "webify-progress",
            ProgressPayload {
                stage: stage.to_string(),
                percent,
            },
        );
    });
    node_manager::restore_build_env(env_backup);
    result.map_err(|err| err.to_string())
}

/// Состояние Node.js/npm: системная пара и портативный рантайм.
#[tauri::command]
async fn node_status(app: AppHandle) -> node_manager::NodeStatus {
    node_manager::status(&app)
}

/// Скачивает официальный LTS Node.js для текущей ОС и распаковывает его
/// в `~/.webify/runtime/node`. Прогресс — события `webify-node-progress`.
#[tauri::command]
async fn install_node(app: AppHandle) -> Result<node_manager::NodeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || node_manager::install(&app))
        .await
        .map_err(|err| format!("Не удалось запустить установку Node.js: {err}"))?
}

/// Список сохранённых проектов в папке результатов `storage_dir`
/// (там же лежат ключи подписи). Отсортирован по свежести сборки.
#[tauri::command]
async fn list_projects(storage_dir: String) -> Vec<SavedProject> {
    list_saved_projects(storage_dir)
}

/// Запрос на обновление проекта: `version_code + 1` и патч-версия
/// `version_name` (`1.0.0 → 1.0.1`).
#[tauri::command]
async fn prepare_update(project: SavedProject) -> BuildRequest {
    prepare_update_request(project)
}

/// Удаляет сохранённый проект; `delete_keys` — вместе с ключами подписи.
#[tauri::command]
async fn delete_project(
    storage_dir: String,
    package_id: String,
    delete_keys: bool,
) -> Result<(), String> {
    delete_saved_project(storage_dir, package_id, delete_keys).map_err(|err| err.to_string())
}

/// Экспорт проекта в `.webify-proj` (конфигурация, иконка и ключи).
/// Возвращает путь к бандлу или `None`, если пользователь отменил диалог.
#[tauri::command]
async fn export_project(
    app: AppHandle,
    storage_dir: String,
    package_id: String,
) -> Result<Option<String>, String> {
    let file_name = format!("{}.webify-proj", package_id.trim());
    let picked = app
        .dialog()
        .file()
        .set_title("Сохранить бандл проекта Webify")
        .set_file_name(&file_name)
        .add_filter("Бандл проекта Webify", &["webify-proj"])
        .blocking_save_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(None);
    };
    let target = path.to_string_lossy().into_owned();
    let saved = export_project_bundle(storage_dir, package_id, target)
        .map_err(|err| err.to_string())?;
    Ok(Some(saved))
}

/// Импорт проекта из `.webify-proj`. Возвращает импортированный проект
/// или `None`, если пользователь отменил диалог.
#[tauri::command]
async fn import_project(
    app: AppHandle,
    storage_dir: String,
) -> Result<Option<SavedProject>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Выберите бандл проекта (.webify-proj)")
        .add_filter("Бандл проекта Webify", &["webify-proj"])
        .blocking_pick_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else {
        return Ok(None);
    };
    let source = path.to_string_lossy().into_owned();
    let project =
        import_project_bundle(storage_dir, source).map_err(|err| err.to_string())?;
    Ok(Some(project))
}

/// Кодирует байты в base64 (для передачи иконки проекта в интерфейс
/// как data URL — без включения файлового протокола Tauri).
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Иконка сохранённого проекта как PNG data URL (или `None`, если файла
/// нет или он слишком большой).
#[tauri::command]
async fn read_icon_data_url(path: String) -> Option<String> {
    let path = PathBuf::from(path.trim());
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    Some(format!("data:image/png;base64,{}", base64_encode(&bytes)))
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

/// Список плагинов Webify из `<storage_dir>/.webify/plugins`.
#[tauri::command]
async fn list_plugins(storage_dir: String) -> Vec<PluginInfo> {
    let dir = storage_dir.trim();
    if dir.is_empty() {
        return Vec::new();
    }
    plugins::list_plugins(Path::new(dir))
}

/// Установка ZIP-плагина с `plugin.json`.
#[tauri::command]
async fn install_plugin_zip(
    storage_dir: String,
    zip_path: String,
) -> Result<PluginInfo, String> {
    let storage = storage_dir.trim();
    let archive = zip_path.trim();
    if storage.is_empty() {
        return Err("Не указана папка хранилища плагинов".to_string());
    }
    if archive.is_empty() {
        return Err("Не указан ZIP-файл плагина".to_string());
    }
    plugins::install_plugin_zip(Path::new(storage), Path::new(archive))
        .map_err(|err| err.to_string())
}

/// Включение или выключение установленного плагина.
#[tauri::command]
async fn set_plugin_enabled(
    storage_dir: String,
    plugin_id: String,
    enabled: bool,
) -> Result<PluginInfo, String> {
    let storage = storage_dir.trim();
    if storage.is_empty() {
        return Err("Не указана папка хранилища плагинов".to_string());
    }
    plugins::set_plugin_enabled(Path::new(storage), &plugin_id, enabled)
        .map_err(|err| err.to_string())
}

/// Удаление пользовательского плагина (встроенные удалить нельзя).
#[tauri::command]
async fn remove_plugin(storage_dir: String, plugin_id: String) -> Result<(), String> {
    let storage = storage_dir.trim();
    if storage.is_empty() {
        return Err("Не указана папка хранилища плагинов".to_string());
    }
    plugins::remove_plugin(Path::new(storage), &plugin_id).map_err(|err| err.to_string())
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
            node_status,
            install_node,
            open_path,
            list_projects,
            prepare_update,
            delete_project,
            export_project,
            import_project,
            read_icon_data_url,
            list_plugins,
            install_plugin_zip,
            set_plugin_enabled,
            remove_plugin,
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить Webify");
}
