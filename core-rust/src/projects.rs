//! Сохранённые проекты («Мои проекты») и обновление в один клик.
//!
//! После каждой успешной сборки `build_with_progress` кладёт описание
//! проекта в `<output_dir>/.webify/projects/<package_id>.json` и копию
//! иконки в `<output_dir>/.webify/projects/<package_id>.png`. Рядом, в
//! `.webify/keys/<package_id>.p8` (+ `.crt.der`), лежит ключ подписи —
//! если он на месте, обновление Android-приложения встанет поверх старой
//! версии.
//!
//! Модуль умеет:
//!
//! * перечислять сохранённые проекты (`list_saved_projects`);
//! * готовить запрос на обновление: `version_code + 1` и патч-версия
//!   `version_name` (`1.0.0 → 1.0.1`) (`prepare_update_request`);
//! * удалять проект (и, по желанию, его ключи подписи);
//! * упаковывать проект, иконку и ключи в один `.webify-proj` (ZIP) и
//!   импортировать его на другом устройстве.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::config::{resolve_package_id, sanitize_package_id};
use crate::error::{Result, WebifyError};
use crate::icon::IconRgba;
use crate::signing::{file_stem, key_store_dir, write_private_file};
use crate::types::{BuildArtifact, BuildRequest};

/// Версия схемы `SavedProject`.
pub const PROJECT_SCHEMA_VERSION: u32 = 1;
/// Версия схемы бандла `.webify-proj`.
pub const BUNDLE_SCHEMA_VERSION: u32 = 1;
/// Идентификатор формата в `bundle.json`.
pub const BUNDLE_FORMAT: &str = "webify-proj";
/// Расширение файла бандла проекта.
pub const BUNDLE_EXTENSION: &str = ".webify-proj";

/// Верхние границы размеров записей при импорте (защита от zip-бомб).
const MAX_PROJECT_JSON_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ICON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_KEY_BYTES: u64 = 1024 * 1024;
const MAX_BUNDLE_META_BYTES: u64 = 64 * 1024;

/// Сохранённый проект приложения.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SavedProject {
    /// Версия схемы записи (`PROJECT_SCHEMA_VERSION`).
    #[serde(default = "default_project_schema")]
    pub schema_version: u32,
    /// Настройки сборки (нормализованные).
    pub request: BuildRequest,
    /// Время последней успешной сборки (Unix, секунды).
    #[serde(default)]
    pub last_built_at: i64,
    /// Папка, в которую собирался проект (там же лежат ключи и иконка).
    #[serde(default)]
    pub last_output_dir: String,
    /// Файлы последней сборки.
    #[serde(default)]
    pub last_artifacts: Vec<BuildArtifact>,
    /// Есть ли в `.webify/keys/` ключ подписи `<package_id>.p8`.
    #[serde(default)]
    pub has_signing_key: bool,
    /// Путь к копии иконки в `.webify/projects/<package_id>.png` (если есть).
    #[serde(default)]
    pub icon_path: Option<String>,
}

fn default_project_schema() -> u32 {
    PROJECT_SCHEMA_VERSION
}

/// Метаданные бандла `.webify-proj` (`bundle.json` внутри ZIP).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct BundleMeta {
    format: String,
    schema_version: u32,
    package_id: String,
    created_at: i64,
}

/// Папка сохранённых проектов внутри хранилища (`<storage_dir>/.webify/projects`).
pub fn projects_dir(storage_dir: &Path) -> PathBuf {
    storage_dir.join(".webify").join("projects")
}

fn project_json_path(storage_dir: &Path, package_id: &str) -> PathBuf {
    projects_dir(storage_dir).join(format!("{}.json", file_stem(package_id)))
}

fn project_icon_path(storage_dir: &Path, package_id: &str) -> PathBuf {
    projects_dir(storage_dir).join(format!("{}.png", file_stem(package_id)))
}

fn key_paths(storage_dir: &Path, package_id: &str) -> (PathBuf, PathBuf) {
    let dir = key_store_dir(storage_dir);
    let stem = file_stem(package_id);
    (
        dir.join(format!("{stem}.p8")),
        dir.join(format!("{stem}.crt.der")),
    )
}

fn has_signing_key(storage_dir: &Path, package_id: &str) -> bool {
    if package_id.trim().is_empty() {
        return false;
    }
    key_paths(storage_dir, package_id).0.is_file()
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn set_private_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Пишет `project.json` в `<storage_dir>/.webify/projects/`.
fn write_project_file(storage_dir: &Path, project: &SavedProject) -> Result<PathBuf> {
    let dir = projects_dir(storage_dir);
    fs::create_dir_all(&dir).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать папку проектов «{}»: {err}",
            dir.display()
        ))
    })?;
    let path = project_json_path(storage_dir, &project.request.package_id);
    let mut json = serde_json::to_string_pretty(project)
        .map_err(|err| WebifyError::build(format!("Не удалось сохранить проект: {err}")))?;
    json.push('\n');
    fs::write(&path, json).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })?;
    Ok(path)
}

/// Читает `project.json` из папки проектов (без пересчёта флагов).
fn read_project_file(path: &Path) -> std::result::Result<SavedProject, String> {
    let text = fs::read_to_string(path).map_err(|err| err.to_string())?;
    let mut project: SavedProject =
        serde_json::from_str(&text).map_err(|err| format!("JSON: {err}"))?;
    if project.schema_version == 0 {
        project.schema_version = PROJECT_SCHEMA_VERSION;
    }
    if project.request.package_id.trim().is_empty() {
        return Err("не указан package_id".to_string());
    }
    Ok(project)
}

/// Сохраняет (или обновляет) проект после успешной сборки.
///
/// Кладёт иконку в `<output_dir>/.webify/projects/<package_id>.png`,
/// записывает `SavedProject` в `.json` и возвращает его.
pub fn save_project(
    output_dir: &Path,
    request: &BuildRequest,
    artifacts: &[BuildArtifact],
    icon: &IconRgba,
) -> Result<SavedProject> {
    let package_id = request.package_id.trim();
    if package_id.is_empty() {
        return Err(WebifyError::invalid("Не указан package id проекта"));
    }

    let dir = projects_dir(output_dir);
    fs::create_dir_all(&dir).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать папку проектов «{}»: {err}",
            dir.display()
        ))
    })?;

    let icon_path = project_icon_path(output_dir, package_id);
    let png = icon.to_png()?;
    fs::write(&icon_path, &png).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось сохранить иконку проекта «{}»: {err}",
            icon_path.display()
        ))
    })?;
    let icon_path_str = icon_path.to_string_lossy().into_owned();

    let mut saved_request = request.clone();
    // Иконка теперь лежит в папке проекта: сборка обновления не зависит
    // от исходного файла, который пользователь мог удалить.
    saved_request.icon_path = Some(icon_path_str.clone());

    let project = SavedProject {
        schema_version: PROJECT_SCHEMA_VERSION,
        request: saved_request,
        last_built_at: now_unix(),
        last_output_dir: output_dir.to_string_lossy().into_owned(),
        last_artifacts: artifacts.to_vec(),
        has_signing_key: has_signing_key(output_dir, package_id),
        icon_path: Some(icon_path_str),
    };

    write_project_file(output_dir, &project)?;
    Ok(project)
}

/// Возвращает список сохранённых проектов, отсортированный по дате
/// последней сборки (сначала самые свежие). Битые файлы пропускаются.
pub fn list_saved_projects(storage_dir: &Path) -> Vec<SavedProject> {
    let dir = projects_dir(storage_dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut items: Vec<(SavedProject, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(mut project) = read_project_file(&path) else {
            continue;
        };

        let package_id = project.request.package_id.clone();
        project.has_signing_key = has_signing_key(storage_dir, &package_id);
        project.icon_path = resolve_icon_path(storage_dir, &project);

        let modified = fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .unwrap_or(UNIX_EPOCH);
        items.push((project, modified));
    }

    items.sort_by(|(a, a_time), (b, b_time)| {
        b.last_built_at
            .cmp(&a.last_built_at)
            .then_with(|| b_time.cmp(a_time))
            .then_with(|| a.request.package_id.cmp(&b.request.package_id))
    });
    items.into_iter().map(|(project, _)| project).collect()
}

/// Ищет актуальный файл иконки проекта: сначала копию в папке проектов,
/// затем путь из записи, затем путь из `request.icon_path`.
fn resolve_icon_path(storage_dir: &Path, project: &SavedProject) -> Option<String> {
    let copy = project_icon_path(storage_dir, &project.request.package_id);
    if copy.is_file() {
        return Some(copy.to_string_lossy().into_owned());
    }
    for candidate in [
        project.icon_path.as_deref(),
        project.request.icon_path.as_deref(),
    ] {
        let Some(raw) = candidate.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        if Path::new(raw).is_file() {
            return Some(raw.to_string());
        }
    }
    None
}

/// Готовит запрос на обновление по сохранённому проекту:
/// `version_code + 1`, патч-версия `version_name + 1` (`1.0.0 → 1.0.1`),
/// package id и ключ подписи остаются прежними.
pub fn prepare_update_request(project: &SavedProject) -> BuildRequest {
    let mut request = project.request.clone();
    // Валидный package id из сохранённого проекта остаётся неизменным —
    // обновление подписывается тем же ключом и ставится поверх старой
    // версии. Уникальный суффикс, выданный при создании проекта, тоже
    // сохраняется. Новый id генерируется только если в проекте он пуст.
    request.package_id = resolve_package_id(request.package_id.trim(), &request.app_name);
    request.version_code = request.version_code.saturating_add(1).max(1);
    request.version_name = bump_version_name(&request.version_name);

    // Для сборки обновления важнее всего копия иконки в папке проекта,
    // чтобы не зависеть от исходного файла пользователя.
    let copy = project
        .icon_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let from_request = request
        .icon_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    request.icon_path = copy
        .or(from_request)
        .map(|path| path.to_string_lossy().into_owned());
    request
}

/// Удаляет проект (JSON и копию иконки) и, если `delete_keys`, его ключи
/// подписи `.p8` и `.crt.der`.
pub fn delete_saved_project(
    storage_dir: &Path,
    package_id: &str,
    delete_keys: bool,
) -> Result<()> {
    let package_id = package_id.trim();
    if package_id.is_empty() {
        return Err(WebifyError::invalid("Не указан package id проекта"));
    }

    let mut paths = vec![
        project_json_path(storage_dir, package_id),
        project_icon_path(storage_dir, package_id),
    ];
    if delete_keys {
        let (key, cert) = key_paths(storage_dir, package_id);
        paths.push(key);
        paths.push(cert);
    }

    for path in paths {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(WebifyError::Io(format!(
                    "Не удалось удалить «{}»: {err}",
                    path.display()
                )))
            }
        }
    }
    Ok(())
}

/// Упаковывает проект, иконку и ключи подписи в ZIP `.webify-proj`.
///
/// Внутри архива: `bundle.json`, `project.json`, `icon.png` (если есть) и
/// `keys/<package_id>.p8` + `keys/<package_id>.crt.der` (если есть).
/// Возвращает путь к созданному файлу бандла.
pub fn export_project_bundle(
    storage_dir: &Path,
    package_id: &str,
    bundle_path: &Path,
) -> Result<String> {
    let package_id = package_id.trim();
    if package_id.is_empty() {
        return Err(WebifyError::invalid("Не указан package id проекта"));
    }
    if bundle_path.as_os_str().is_empty() {
        return Err(WebifyError::invalid("Не указан файл для экспорта проекта"));
    }

    let project_file = project_json_path(storage_dir, package_id);
    let mut project = read_project_file(&project_file).map_err(|err| {
        WebifyError::invalid(format!(
            "Сохранённый проект «{package_id}» не найден или повреждён: {err}"
        ))
    })?;
    project.has_signing_key = has_signing_key(storage_dir, package_id);
    project.icon_path = resolve_icon_path(storage_dir, &project);

    // Если расширение не указано — добавляем .webify-proj.
    let mut target = bundle_path.to_path_buf();
    if target.extension().is_none() {
        let mut name = target
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| std::ffi::OsString::from("project"));
        name.push(BUNDLE_EXTENSION);
        target.set_file_name(name);
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| {
                WebifyError::Io(format!(
                    "Не удалось создать папку «{}»: {err}",
                    parent.display()
                ))
            })?;
        }
    }

    let meta = BundleMeta {
        format: BUNDLE_FORMAT.to_string(),
        schema_version: BUNDLE_SCHEMA_VERSION,
        package_id: project.request.package_id.clone(),
        created_at: now_unix(),
    };
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|err| WebifyError::build(format!("Не удалось собрать заголовок бандла: {err}")))?;
    let mut project_json = serde_json::to_string_pretty(&project)
        .map_err(|err| WebifyError::build(format!("Не удалось собрать описание проекта: {err}")))?;
    project_json.push('\n');

    let file = fs::File::create(&target).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать бандл «{}»: {err}",
            target.display()
        ))
    })?;
    let mut writer = ZipWriter::new(file);
    // Опции создаются на каждую запись: не полагаемся на Copy у SimpleFileOptions.
    let deflated = || {
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644)
    };
    let private = || {
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o600)
    };

    let mut put = |name: &str, bytes: &[u8], options: SimpleFileOptions| -> Result<()> {
        writer
            .start_file(name, options)
            .map_err(|err| WebifyError::build(format!("ZIP: {err}")))?;
        writer
            .write_all(bytes)
            .map_err(|err| WebifyError::Io(format!("Не удалось записать «{name}» в бандл: {err}")))
    };

    put("bundle.json", meta_json.as_bytes(), deflated())?;
    put("project.json", project_json.as_bytes(), deflated())?;

    if let Some(icon_raw) = project.icon_path.as_deref() {
        let icon_path = Path::new(icon_raw);
        if icon_path.is_file() {
            let bytes = fs::read(icon_path).map_err(|err| {
                WebifyError::Io(format!(
                    "Не удалось прочитать иконку «{}»: {err}",
                    icon_path.display()
                ))
            })?;
            put("icon.png", &bytes, deflated())?;
        }
    }

    let stem = file_stem(package_id);
    let (key_path, cert_path) = key_paths(storage_dir, package_id);
    if key_path.is_file() {
        let bytes = fs::read(&key_path).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось прочитать ключ подписи «{}»: {err}",
                key_path.display()
            ))
        })?;
        put(&format!("keys/{stem}.p8"), &bytes, private())?;
    }
    if cert_path.is_file() {
        let bytes = fs::read(&cert_path).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось прочитать сертификат «{}»: {err}",
                cert_path.display()
            ))
        })?;
        put(&format!("keys/{stem}.crt.der"), &bytes, private())?;
    }

    let mut file = writer
        .finish()
        .map_err(|err| WebifyError::build(format!("ZIP: {err}")))?;
    file.flush()
        .map_err(|err| WebifyError::Io(format!("Не удалось дописать бандл: {err}")))?;
    drop(file);
    set_private_permissions(&target);

    Ok(target.to_string_lossy().into_owned())
}

/// Читает запись ZIP-архива целиком, но не больше `limit` байт.
fn read_zip_entry(
    archive: &mut ZipArchive<fs::File>,
    name: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>> {
    let mut entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(err) => {
            return Err(WebifyError::build(format!(
                "Повреждён бандл проекта: {err}"
            )))
        }
    };
    if entry.size() > limit {
        return Err(WebifyError::invalid(format!(
            "Слишком большой файл «{name}» в бандле проекта"
        )));
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось прочитать «{name}» из бандла проекта: {err}"
        ))
    })?;
    Ok(Some(bytes))
}

/// Импортирует бандл `.webify-proj` в `storage_dir`: восстанавливает
/// `project.json`, копию иконки и ключи подписи, после чего проект можно
/// обновлять на этом устройстве.
pub fn import_project_bundle(storage_dir: &Path, bundle_path: &Path) -> Result<SavedProject> {
    if bundle_path.as_os_str().is_empty() {
        return Err(WebifyError::invalid("Не указан файл бандла проекта"));
    }
    let file = fs::File::open(bundle_path).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось открыть бандл «{}»: {err}",
            bundle_path.display()
        ))
    })?;
    let mut archive = ZipArchive::new(file).map_err(|err| {
        WebifyError::invalid(format!("Не удалось открыть бандл проекта (ZIP): {err}"))
    })?;

    if let Some(meta_bytes) = read_zip_entry(&mut archive, "bundle.json", MAX_BUNDLE_META_BYTES)? {
        let meta: BundleMeta = serde_json::from_slice(&meta_bytes).map_err(|err| {
            WebifyError::invalid(format!("Повреждён заголовок бандла проекта: {err}"))
        })?;
        if meta.format != BUNDLE_FORMAT {
            return Err(WebifyError::invalid(
                "Это не бандл проекта Webify (.webify-proj)",
            ));
        }
        if meta.schema_version > BUNDLE_SCHEMA_VERSION {
            return Err(WebifyError::invalid(format!(
                "Бандл создан более новой версией Webify (схема {} > {})",
                meta.schema_version, BUNDLE_SCHEMA_VERSION
            )));
        }
    }

    let project_bytes = read_zip_entry(&mut archive, "project.json", MAX_PROJECT_JSON_BYTES)?
        .ok_or_else(|| {
            WebifyError::invalid("В бандле нет project.json — это не проект Webify")
        })?;
    let mut project: SavedProject = serde_json::from_slice(&project_bytes).map_err(|err| {
        WebifyError::invalid(format!("Повреждён project.json в бандле: {err}"))
    })?;
    if project.schema_version > PROJECT_SCHEMA_VERSION {
        return Err(WebifyError::invalid(format!(
            "Проект создан более новой версией Webify (схема {} > {})",
            project.schema_version, PROJECT_SCHEMA_VERSION
        )));
    }
    project.schema_version = PROJECT_SCHEMA_VERSION;

    let raw_package = project.request.package_id.trim();
    if raw_package.is_empty() {
        return Err(WebifyError::invalid("В бандле проекта не указан package_id"));
    }
    let package_id = sanitize_package_id(raw_package, &project.request.app_name);
    project.request.package_id = package_id.clone();

    let projects = projects_dir(storage_dir);
    fs::create_dir_all(&projects).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать папку проектов «{}»: {err}",
            projects.display()
        ))
    })?;

    // Иконка: копируем в папку проектов, чтобы она не зависела от путей
    // с другого устройства.
    let icon_target = project_icon_path(storage_dir, &package_id);
    let icon_bytes = read_zip_entry(&mut archive, "icon.png", MAX_ICON_BYTES)?;
    let icon_copy = match icon_bytes {
        Some(bytes) if !bytes.is_empty() => {
            fs::write(&icon_target, &bytes).map_err(|err| {
                WebifyError::Io(format!(
                    "Не удалось сохранить иконку проекта «{}»: {err}",
                    icon_target.display()
                ))
            })?;
            Some(icon_target.to_string_lossy().into_owned())
        }
        _ => None,
    };
    project.icon_path = icon_copy.clone();
    project.request.icon_path = match icon_copy {
        Some(path) => Some(path),
        None => project
            .request
            .icon_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .filter(|p| Path::new(p).is_file())
            .map(|p| p.to_string()),
    };

    // Ключи подписи: только плоские имена `keys/*.p8` и `keys/*.crt.der`,
    // переименовываем под актуальный package_id.
    let mut key_entries: Vec<(String, &'static str)> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|err| {
            WebifyError::invalid(format!("Повреждён бандл проекта (ZIP): {err}"))
        })?;
        let name = entry.name().to_string();
        let Some(rest) = name.strip_prefix("keys/") else {
            continue;
        };
        if rest.is_empty() || rest.contains('/') || rest.contains('\\') || rest.contains("..") {
            continue;
        }
        if rest.ends_with(".p8") {
            key_entries.push((name, "p8"));
        } else if rest.ends_with(".crt.der") {
            key_entries.push((name, "crt"));
        }
    }
    if !key_entries.is_empty() {
        let key_dir = key_store_dir(storage_dir);
        fs::create_dir_all(&key_dir).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось создать каталог ключей подписи «{}»: {err}",
                key_dir.display()
            ))
        })?;
        let (key_target, cert_target) = key_paths(storage_dir, &package_id);
        for (entry_name, kind) in key_entries {
            let Some(bytes) = read_zip_entry(&mut archive, &entry_name, MAX_KEY_BYTES)? else {
                continue;
            };
            let target = if kind == "p8" { &key_target } else { &cert_target };
            write_private_file(target, &bytes)?;
        }
    }

    project.last_output_dir = storage_dir.to_string_lossy().into_owned();
    project.has_signing_key = has_signing_key(storage_dir, &package_id);
    write_project_file(storage_dir, &project)?;
    Ok(project)
}

// ---------------------------------------------------------------------------
// Версии
// ---------------------------------------------------------------------------

/// Увеличивает последнюю цифру в десятичной строке (с переносом разряда).
fn increment_decimal(digits: &str) -> String {
    let mut bytes: Vec<u8> = digits.bytes().rev().collect();
    let mut carry = true;
    for byte in bytes.iter_mut() {
        if !carry {
            break;
        }
        if *byte < b'9' {
            *byte += 1;
            carry = false;
        } else {
            *byte = b'0';
        }
    }
    if carry {
        bytes.push(b'1');
    }
    bytes.reverse();
    String::from_utf8(bytes).unwrap_or_else(|_| digits.to_string())
}

/// Находит последнюю непрерывную группу ASCII-цифр: `(начало, конец)`.
fn last_digit_span(text: &str) -> Option<(usize, usize)> {
    let mut end: Option<usize> = None;
    for (index, ch) in text.char_indices().rev() {
        if ch.is_ascii_digit() {
            if end.is_none() {
                end = Some(index + 1);
            }
        } else if let Some(end_index) = end {
            return Some((index + 1, end_index));
        }
    }
    end.map(|end_index| (0, end_index))
}

/// Патч-инкремент версии: `1.0.0 → 1.0.1`, `1.0 → 1.0.1`,
/// `v2.3.4 → v2.3.5`, `1.2.3-beta → 1.2.4-beta`, `1.0.0+45 → 1.0.0+46`.
///
/// Суффикс предвыпуска (`-beta`) сохраняется, префикс `v` — тоже.
/// Для нечисловых версий увеличивается последняя группа цифр, а если её
/// нет — дописывается `.1`.
pub fn bump_version_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "1.0.1".to_string();
    }

    // Суффикс предвыпуска/сборки (-beta, -rc1, +build): отделяем только
    // если после разделителя идёт не цифра (иначе это часть номера).
    let suffix_at = trimmed.char_indices().find_map(|(index, ch)| {
        if index == 0 || (ch != '-' && ch != '+') {
            return None;
        }
        let next = trimmed[index + ch.len_utf8()..].chars().next();
        match next {
            Some(next_ch) if !next_ch.is_ascii_digit() => Some(index),
            _ => None,
        }
    });
    let (core_raw, suffix) = match suffix_at {
        Some(index) => (&trimmed[..index], &trimmed[index..]),
        None => (trimmed, ""),
    };

    // Префикс v/V сохраняем, если дальше идёт цифра.
    let (v_prefix, core) = {
        let mut chars = core_raw.chars();
        match chars.next() {
            Some(prefix @ ('v' | 'V'))
                if chars.next().map(|c| c.is_ascii_digit()).unwrap_or(false) =>
            {
                core_raw.split_at(prefix.len_utf8())
            }
            _ => ("", core_raw),
        }
    };

    let segments: Vec<&str> = core.split('.').collect();
    let numeric = !core.is_empty()
        && segments
            .iter()
            .all(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()));
    if numeric {
        let mut parts: Vec<String> = segments.iter().map(|s| s.to_string()).collect();
        while parts.len() < 3 {
            parts.push("0".to_string());
        }
        let last = parts.len() - 1;
        parts[last] = increment_decimal(&parts[last]);
        return format!("{v_prefix}{}{suffix}", parts.join("."));
    }

    if let Some((start, end)) = last_digit_span(core) {
        let mut out = String::with_capacity(trimmed.len() + 2);
        out.push_str(v_prefix);
        out.push_str(&core[..start]);
        out.push_str(&increment_decimal(&core[start..end]));
        out.push_str(&core[end..]);
        out.push_str(suffix);
        return out;
    }

    format!("{core_raw}{suffix}.1")
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::load_icon;
    use crate::signing::load_or_create_identity;
    use crate::types::{Platform, SourceKind};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webify-projects-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_request(package_id: &str, version_name: &str, version_code: u32) -> BuildRequest {
        BuildRequest {
            app_name: "Моё приложение".into(),
            package_id: package_id.into(),
            source_kind: SourceKind::Url,
            source: "https://example.com".into(),
            icon_path: None,
            platforms: vec![Platform::Android],
            theme_color: "#006A60".into(),
            background_color: "#F4FBF7".into(),
            version_name: version_name.into(),
            version_code,
            fullscreen: false,
            allow_zoom: false,
            pull_to_refresh: true,
            allow_devtools: false,
            pin_code: "1234".into(),
            orientation: "auto".into(),
            update_url: "https://example.com/webify-update.json".into(),
            build_mode: crate::types::BuildMode::default(),
            cache_dir: String::new(),
            camera: false,
            microphone: false,
            geolocation: false,
            notifications: false,
            window_width: 1280,
            window_height: 800,
            window_resizable: true,
        }
    }

    fn sample_artifacts(dir: &Path) -> Vec<BuildArtifact> {
        vec![BuildArtifact {
            platform: Platform::Android,
            path: dir.join("Moe-prilozhenie.apk").to_string_lossy().into_owned(),
            size_bytes: 12345,
            display_name: "Moe-prilozhenie.apk".into(),
        }]
    }

    #[test]
    fn bumps_version_names() {
        assert_eq!(bump_version_name("1.0.0"), "1.0.1");
        assert_eq!(bump_version_name("1.0"), "1.0.1");
        assert_eq!(bump_version_name("1"), "1.0.1");
        assert_eq!(bump_version_name("1.2.3"), "1.2.4");
        assert_eq!(bump_version_name("1.9.9"), "1.9.10");
        assert_eq!(bump_version_name("v2.3.4"), "v2.3.5");
        assert_eq!(bump_version_name("1.2.3-beta"), "1.2.4-beta");
        assert_eq!(bump_version_name("1.2.3-rc1"), "1.2.4-rc1");
        assert_eq!(bump_version_name("1.0.0+45"), "1.0.0+46");
        assert_eq!(bump_version_name("release-2"), "release-3");
        assert_eq!(bump_version_name(""), "1.0.1");
    }

    #[test]
    fn saves_project_with_icon_and_metadata() {
        let tmp = temp_dir("save");
        let request = sample_request("org.webify.demo", "1.0.0", 3);
        let artifacts = sample_artifacts(&tmp);
        let icon = load_icon(None).unwrap();

        let saved = save_project(&tmp, &request, &artifacts, &icon).unwrap();
        assert_eq!(saved.schema_version, PROJECT_SCHEMA_VERSION);
        assert_eq!(saved.request.package_id, "org.webify.demo");
        assert_eq!(saved.last_output_dir, tmp.to_string_lossy().into_owned());
        assert_eq!(saved.last_artifacts, artifacts);
        assert!(!saved.has_signing_key, "ключ ещё не создан");

        let json_path = tmp
            .join(".webify")
            .join("projects")
            .join("org.webify.demo.json");
        let icon_path = tmp
            .join(".webify")
            .join("projects")
            .join("org.webify.demo.png");
        assert!(json_path.is_file());
        assert!(icon_path.is_file());
        assert_eq!(
            saved.icon_path.as_deref(),
            Some(icon_path.to_string_lossy().as_ref())
        );
        // Иконка скопирована, а запрос ссылается на копию.
        assert_eq!(
            saved.request.icon_path.as_deref(),
            Some(icon_path.to_string_lossy().as_ref())
        );
        let png = fs::read(&icon_path).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        // Второй проект с ключом подписи и более свежим временем.
        let request2 = sample_request("org.webify.second", "2.0.0", 1);
        load_or_create_identity(&tmp, "org.webify.second", "Second").unwrap();
        let saved2 = save_project(&tmp, &request2, &[], &icon).unwrap();
        assert!(saved2.has_signing_key);

        // Искусственно состарим первый проект, чтобы проверить сортировку.
        let mut first: SavedProject = serde_json::from_str(&fs::read_to_string(&json_path).unwrap()).unwrap();
        first.last_built_at = saved2.last_built_at - 100;
        fs::write(&json_path, serde_json::to_string_pretty(&first).unwrap()).unwrap();

        let listed = list_saved_projects(&tmp);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].request.package_id, "org.webify.second");
        assert!(listed[0].has_signing_key);
        assert_eq!(listed[1].request.package_id, "org.webify.demo");
        assert!(!listed[1].has_signing_key);
        assert_eq!(
            listed[1].icon_path.as_deref(),
            Some(icon_path.to_string_lossy().as_ref())
        );

        // Битый JSON не ломает список.
        fs::write(
            tmp.join(".webify").join("projects").join("broken.json"),
            "{not json",
        )
        .unwrap();
        assert_eq!(list_saved_projects(&tmp).len(), 2);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prepare_update_increments_versions_and_keeps_identity() {
        let tmp = temp_dir("update");
        let request = sample_request("org.webify.demo", "1.0.0", 3);
        let icon = load_icon(None).unwrap();
        let saved = save_project(&tmp, &request, &[], &icon).unwrap();

        let update = prepare_update_request(&saved);
        assert_eq!(update.version_code, 4);
        assert_eq!(update.version_name, "1.0.1");
        assert_eq!(update.package_id, "org.webify.demo");
        assert_eq!(update.icon_path, saved.icon_path);
        assert_eq!(update.app_name, "Моё приложение");
        assert_eq!(update.pin_code, "1234");

        // Максимальный код не переполняется, пустая версия получает 1.0.1.
        let mut edge = saved.clone();
        edge.request.version_code = u32::MAX;
        edge.request.version_name = String::new();
        let update_edge = prepare_update_request(&edge);
        assert_eq!(update_edge.version_code, u32::MAX);
        assert_eq!(update_edge.version_name, "1.0.1");

        // Ноль превращается в 1.
        let mut zero = saved.clone();
        zero.request.version_code = 0;
        assert_eq!(prepare_update_request(&zero).version_code, 1);

        // Если копию иконки удалили, берётся путь из request, если файл жив.
        fs::remove_file(saved.icon_path.as_ref().unwrap()).unwrap();
        let update_missing = prepare_update_request(&saved);
        assert_eq!(update_missing.icon_path, None);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prepare_update_preserves_generated_unique_package_id() {
        let tmp = temp_dir("update-unique");
        let icon = load_icon(None).unwrap();
        // Проект с уникальным суффиксом, выданным при создании.
        let package = "org.webify.moeprilozhenie.k3f9q2";
        let request = sample_request(package, "1.0.0", 1);
        load_or_create_identity(&tmp, package, &request.app_name).unwrap();
        let saved = save_project(&tmp, &request, &[], &icon).unwrap();

        for _ in 0..3 {
            let update = prepare_update_request(&saved);
            assert_eq!(update.package_id, package, "обновление не должно менять package id");
        }
        assert_eq!(prepare_update_request(&saved).version_code, 2);

        // Два новых проекта с одинаковым именем и пустым package id
        // получают разные package id (и разные ключи при сборке).
        let mut fresh_a = request.clone();
        fresh_a.package_id.clear();
        let mut fresh_b = request.clone();
        fresh_b.package_id.clear();
        let id_a = resolve_package_id(&fresh_a.package_id, &fresh_a.app_name);
        let id_b = resolve_package_id(&fresh_b.package_id, &fresh_b.app_name);
        assert_ne!(id_a, id_b);
        assert!(id_a.starts_with("org.moeprilozhenie."));
        assert!(id_b.starts_with("org.moeprilozhenie."));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn exports_and_imports_bundle_with_keys() {
        let source = temp_dir("export-src");
        let target = temp_dir("export-dst");
        let request = sample_request("org.webify.demo", "1.0.0", 5);
        let artifacts = sample_artifacts(&source);
        let icon = load_icon(None).unwrap();

        let identity = load_or_create_identity(&source, "org.webify.demo", "Демо").unwrap();
        let saved = save_project(&source, &request, &artifacts, &icon).unwrap();
        assert!(saved.has_signing_key);

        let bundle_path = source.join("demo.webify-proj");
        let exported = export_project_bundle(&source, "org.webify.demo", &bundle_path).unwrap();
        assert_eq!(exported, bundle_path.to_string_lossy().into_owned());
        assert!(bundle_path.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&bundle_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Проверяем состав архива.
        let archive = ZipArchive::new(fs::File::open(&bundle_path).unwrap()).unwrap();
        let names: Vec<String> = archive.file_names().map(|s| s.to_string()).collect();
        for expected in [
            "bundle.json",
            "project.json",
            "icon.png",
            "keys/org.webify.demo.p8",
            "keys/org.webify.demo.crt.der",
        ] {
            assert!(names.iter().any(|n| n == expected), "нет записи {expected}: {names:?}");
        }
        drop(archive);

        // Импорт на «другое устройство».
        let imported = import_project_bundle(&target, &bundle_path).unwrap();
        assert_eq!(imported.request.package_id, "org.webify.demo");
        assert_eq!(imported.request.version_name, "1.0.0");
        assert_eq!(imported.request.version_code, 5);
        assert!(imported.has_signing_key);
        assert_eq!(imported.last_output_dir, target.to_string_lossy().into_owned());
        assert_eq!(imported.last_artifacts, artifacts);

        let target_json = target
            .join(".webify")
            .join("projects")
            .join("org.webify.demo.json");
        let target_icon = target
            .join(".webify")
            .join("projects")
            .join("org.webify.demo.png");
        let target_key = target
            .join(".webify")
            .join("keys")
            .join("org.webify.demo.p8");
        let target_cert = target
            .join(".webify")
            .join("keys")
            .join("org.webify.demo.crt.der");
        assert!(target_json.is_file());
        assert!(target_icon.is_file());
        assert!(target_key.is_file());
        assert!(target_cert.is_file());

        // Ключ и сертификат перенесены байт в байт.
        let src_key = fs::read(source.join(".webify").join("keys").join("org.webify.demo.p8")).unwrap();
        assert_eq!(fs::read(&target_key).unwrap(), src_key);
        let src_cert = source.join(".webify").join("keys").join("org.webify.demo.crt.der");
        assert_eq!(fs::read(&target_cert).unwrap(), fs::read(&src_cert).unwrap());
        assert_eq!(identity.cert_der, fs::read(&target_cert).unwrap());
        // Иконка — та же копия, а путь указывает в новое хранилище.
        assert_eq!(
            fs::read(&target_icon).unwrap(),
            fs::read(saved.icon_path.as_ref().unwrap()).unwrap()
        );
        assert_eq!(
            imported.icon_path.as_deref(),
            Some(target_icon.to_string_lossy().as_ref())
        );
        assert_eq!(
            imported.request.icon_path.as_deref(),
            Some(target_icon.to_string_lossy().as_ref())
        );

        let listed = list_saved_projects(&target);
        assert_eq!(listed.len(), 1);
        assert!(listed[0].has_signing_key);
        let update = prepare_update_request(&listed[0]);
        assert_eq!(update.version_code, 6);
        assert_eq!(update.version_name, "1.0.1");

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&target);
    }

    #[test]
    fn export_without_extension_adds_suffix() {
        let tmp = temp_dir("export-ext");
        let request = sample_request("org.webify.demo", "1.0.0", 1);
        let icon = load_icon(None).unwrap();
        save_project(&tmp, &request, &[], &icon).unwrap();

        let exported = export_project_bundle(&tmp, "org.webify.demo", &tmp.join("backup")).unwrap();
        assert!(exported.ends_with("backup.webify-proj"));
        assert!(Path::new(&exported).is_file());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn delete_removes_project_and_optionally_keys() {
        let tmp = temp_dir("delete");
        let request = sample_request("org.webify.demo", "1.0.0", 1);
        let icon = load_icon(None).unwrap();
        load_or_create_identity(&tmp, "org.webify.demo", "Демо").unwrap();
        save_project(&tmp, &request, &[], &icon).unwrap();
        assert_eq!(list_saved_projects(&tmp).len(), 1);

        delete_saved_project(&tmp, "org.webify.demo", false).unwrap();
        assert!(list_saved_projects(&tmp).is_empty());
        assert!(!tmp.join(".webify").join("projects").join("org.webify.demo.json").exists());
        assert!(!tmp.join(".webify").join("projects").join("org.webify.demo.png").exists());
        assert!(tmp.join(".webify").join("keys").join("org.webify.demo.p8").is_file());
        assert!(tmp.join(".webify").join("keys").join("org.webify.demo.crt.der").is_file());

        // Повторное удаление с ключами идемпотентно.
        delete_saved_project(&tmp, "org.webify.demo", true).unwrap();
        assert!(!tmp.join(".webify").join("keys").join("org.webify.demo.p8").exists());
        assert!(!tmp.join(".webify").join("keys").join("org.webify.demo.crt.der").exists());
        assert!(matches!(
            delete_saved_project(&tmp, "   ", false),
            Err(WebifyError::InvalidInput(_))
        ));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn import_rejects_newer_schema_and_garbage() {
        let tmp = temp_dir("import-bad");
        let bundle = tmp.join("bad.webify-proj");

        // Бандл с project.json более новой схемы.
        {
            let file = fs::File::create(&bundle).unwrap();
            let mut writer = ZipWriter::new(file);
            let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            let mut request_value = serde_json::to_value(sample_request("org.webify.demo", "1.0.0", 1)).unwrap();
            request_value["version_name"] = serde_json::Value::String("1.0.0".into());
            let project_json = serde_json::json!({
                "schema_version": PROJECT_SCHEMA_VERSION + 1,
                "request": request_value,
                "last_built_at": 0,
                "last_output_dir": "",
                "last_artifacts": [],
                "has_signing_key": false,
                "icon_path": null
            })
            .to_string();
            writer.start_file("project.json", options).unwrap();
            writer.write_all(project_json.as_bytes()).unwrap();
            writer.finish().unwrap();
        }
        assert!(matches!(
            import_project_bundle(&tmp, &bundle),
            Err(WebifyError::InvalidInput(_))
        ));

        // Не ZIP вовсе.
        let garbage = tmp.join("garbage.webify-proj");
        fs::write(&garbage, b"not a zip").unwrap();
        assert!(matches!(
            import_project_bundle(&tmp, &garbage),
            Err(WebifyError::InvalidInput(_))
        ));

        let _ = fs::remove_dir_all(&tmp);
    }
}
