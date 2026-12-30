//! `webify-cli` — небольшая CLI-обёртка над `webify-core` для
//! MCP-сервера (`mcp-server/server.py`) и ИИ-агентов.
//!
//! Все команды печатают в stdout один JSON-объект `{"ok": true, ...}`,
//! а прогресс и ошибки — в stderr (и JSON `{"ok": false, "error": ...}`
//! в stdout при ошибке; код выхода 1).
//!
//! Команды:
//!   webify-cli version
//!   webify-cli templates
//!   webify-cli build --output <dir> [--request <file|->]
//!   webify-cli list --storage <dir>
//!   webify-cli update --storage <dir> --package-id <id> [--output <dir>]
//!                     [--platforms android,windows,...] [--version-name X]

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{json, Value};

use webify_core::builder::build_with_progress;
use webify_core::config::sanitize_version_name;
use webify_core::ffi::new_build_request;
use webify_core::plugins::{self, PluginInfo};
use webify_core::projects::{list_saved_projects, prepare_update_request};
use webify_core::signing::{file_stem, key_store_dir};
use webify_core::templates::{
    templates_status, TEMPLATE_BASE_APK, TEMPLATE_RUNNER_LINUX, TEMPLATE_RUNNER_MACOS,
    TEMPLATE_RUNNER_WINDOWS,
};
use webify_core::projects::SavedProject;
use webify_core::types::{BuildMode, BuildReport, BuildRequest, Platform, SourceKind};

const USAGE: &str = "\
webify-cli — сборка приложений Webify для ИИ-агентов

Команды:
  version
  templates
  build --output <dir> [--request <file|->]
  list --storage <dir>
  update --storage <dir> --package-id <id> [--output <dir>]
         [--platforms android,windows,linux,macos] [--version-name X]
  plugins --storage <dir>
  plugin-install --storage <dir> --zip <plugin.zip>
  plugin-toggle --storage <dir> --id <plugin-id> --enabled <true|false>
  plugin-remove --storage <dir> --id <plugin-id>

JSON-запрос для build (все поля кроме app_name и source необязательны):
  {
    \"app_name\": \"My App\",
    \"source\": \"https://example.com\" | \"<html>...\" | \"/path/app.zip\" | \"/path/site\",
    \"source_kind\": \"url\" | \"html\" | \"zip\" | \"folder\" | \"google_ai_studio\",   // можно не указывать
    \"platforms\": [\"android\", \"windows\", \"linux\", \"macos\"],
    \"package_id\": \"...\",         // пусто/нет — уникальный id с суффиксом
    \"icon_path\": \"...\", \"pin_code\": \"1234\", \"orientation\": \"auto\",
    \"version_name\": \"1.0.0\", \"version_code\": 1,
    \"camera\": false, \"microphone\": false, \"geolocation\": false, \"notifications\": false,
    \"fullscreen\": false, \"allow_zoom\": false, \"pull_to_refresh\": true,
    \"allow_devtools\": false, \"update_url\": \"\",
    \"build_mode\": \"rust_offline\" | \"babel_online\",   // устарело, оставлено для совместимости
    \"cache_dir\": \"\",
    \"window_width\": 1280, \"window_height\": 800, \"window_resizable\": true
  }
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(value) => {
            print_json(&value);
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(
                std::io::stderr(),
                "webify-cli: {err}"
            );
            print_json(&json!({ "ok": false, "error": err }));
            ExitCode::from(1)
        }
    }
}

fn print_json(value: &Value) {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

fn run(args: &[String]) -> Result<Value, String> {
    let Some(command) = args.first() else {
        return Ok(json!({
            "ok": true,
            "name": "webify-cli",
            "version": webify_core::ffi::app_version(),
            "usage": USAGE,
        }));
    };
    let rest = &args[1..];
    match command.as_str() {
        "version" | "--version" | "-V" => Ok(json!({
            "ok": true,
            "version": webify_core::ffi::app_version(),
        })),
        "help" | "--help" | "-h" => Ok(json!({
            "ok": true,
            "usage": USAGE,
        })),
        "templates" | "check-templates" | "check_templates" => cmd_templates(),
        "defaults" | "new-request" => cmd_defaults(rest),
        "build" => cmd_build(rest),
        "list" | "projects" => cmd_list(rest),
        "update" => cmd_update(rest),
        "plugins" | "plugin-list" => cmd_plugins(rest),
        "plugin-install" | "install-plugin" => cmd_plugin_install(rest),
        "plugin-toggle" | "toggle-plugin" => cmd_plugin_toggle(rest),
        "plugin-remove" | "remove-plugin" => cmd_plugin_remove(rest),
        other => Err(format!(
            "неизвестная команда «{other}». Доступно: version, templates, defaults, build, list, update, plugins, plugin-install, plugin-toggle, plugin-remove"
        )),
    }
}

// ---------------------------------------------------------------------------
// Разбор аргументов
// ---------------------------------------------------------------------------

struct Flags {
    positional: Vec<String>,
    values: HashMap<String, String>,
}

impl Flags {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut positional = Vec::new();
        let mut values = HashMap::new();
        let mut index = 0;
        while index < args.len() {
            let arg = &args[index];
            if let Some(body) = arg.strip_prefix("--") {
                if let Some((key, value)) = body.split_once('=') {
                    values.insert(key.to_string(), value.to_string());
                } else {
                    let next = args.get(index + 1);
                    match next {
                        Some(value) if !value.starts_with("--") => {
                            values.insert(body.to_string(), value.clone());
                            index += 1;
                        }
                        _ => {
                            values.insert(body.to_string(), "true".to_string());
                        }
                    }
                }
            } else if arg == "-h" {
                values.insert("help".to_string(), "true".to_string());
            } else {
                positional.push(arg.clone());
            }
            index += 1;
        }
        Ok(Self { positional, values })
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn require(&self, key: &str) -> Result<&str, String> {
        self.get(key)
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("не указан обязательный параметр --{key}"))
    }
}

// ---------------------------------------------------------------------------
// templates / defaults
// ---------------------------------------------------------------------------

fn cmd_templates() -> Result<Value, String> {
    let status = templates_status();
    let files = json!({
        "android": { "file": TEMPLATE_BASE_APK, "present": status.android },
        "windows": { "file": TEMPLATE_RUNNER_WINDOWS, "present": status.windows },
        "linux": { "file": TEMPLATE_RUNNER_LINUX, "present": status.linux },
        "macos": { "file": TEMPLATE_RUNNER_MACOS, "present": status.macos },
    });
    let missing = status.missing();
    let message = if status.is_complete() {
        "Все шаблоны раннеров встроены — можно собирать под все платформы.".to_string()
    } else {
        format!(
            "Не встроены шаблоны: {}. Соберите их по .github/workflows/build.yml и пересоберите webify-core.",
            missing.join(", ")
        )
    };
    Ok(json!({
        "ok": true,
        "templates": status,
        "complete": status.is_complete(),
        "missing": missing,
        "files": files,
        "message": message,
    }))
}

fn cmd_defaults(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let app_name = flags.get("app-name").unwrap_or("My App").to_string();
    let request = new_build_request(app_name);
    Ok(json!({ "ok": true, "request": request }))
}

// ---------------------------------------------------------------------------
// build
// ---------------------------------------------------------------------------

/// Поля запроса, которые принимает `webify-cli build` (все необязательные,
/// кроме `app_name` и `source`). Неизвестные поля игнорируются, чтобы
/// MCP-клиент мог передавать свои метаданные.
#[derive(Debug, Default, Deserialize)]
struct BuildPayload {
    app_name: Option<String>,
    #[serde(default)]
    package_id: Option<String>,
    source: Option<String>,
    #[serde(default)]
    source_kind: Option<String>,
    #[serde(default)]
    platforms: Option<Vec<String>>,
    #[serde(default)]
    icon_path: Option<String>,
    #[serde(default)]
    version_name: Option<String>,
    #[serde(default)]
    version_code: Option<u32>,
    #[serde(default)]
    fullscreen: Option<bool>,
    #[serde(default)]
    allow_zoom: Option<bool>,
    #[serde(default)]
    pull_to_refresh: Option<bool>,
    #[serde(default)]
    allow_devtools: Option<bool>,
    #[serde(default)]
    pin_code: Option<String>,
    #[serde(default)]
    orientation: Option<String>,
    #[serde(default)]
    update_url: Option<String>,
    #[serde(default)]
    build_mode: Option<String>,
    #[serde(default)]
    cache_dir: Option<String>,
    #[serde(default)]
    camera: Option<bool>,
    #[serde(default)]
    microphone: Option<bool>,
    #[serde(default)]
    geolocation: Option<bool>,
    #[serde(default)]
    notifications: Option<bool>,
    #[serde(default)]
    window_width: Option<u32>,
    #[serde(default)]
    window_height: Option<u32>,
    #[serde(default)]
    window_resizable: Option<bool>,
    #[serde(default)]
    theme_color: Option<String>,
    #[serde(default)]
    background_color: Option<String>,
}

fn read_request_payload(flags: &Flags) -> Result<BuildPayload, String> {
    let source_name = flags.get("request").unwrap_or("-");
    let text = if source_name == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|err| format!("не удалось прочитать JSON-запрос из stdin: {err}"))?;
        buf
    } else {
        fs::read_to_string(source_name)
            .map_err(|err| format!("не удалось прочитать файл запроса «{source_name}»: {err}"))?
    };
    if text.trim().is_empty() {
        return Err("пустой JSON-запрос (передайте его в stdin или в --request <file>)".to_string());
    }
    serde_json::from_str::<BuildPayload>(&text)
        .map_err(|err| format!("некорректный JSON-запрос: {err}"))
}

fn parse_source_kind(value: &str) -> Result<SourceKind, String> {
    SourceKind::from_str_loose(value).ok_or_else(|| {
        format!(
            "неизвестный тип источника «{value}» (ожидается url, html, zip, folder или google_ai_studio)"
        )
    })
}

fn detect_source_kind(source: &str) -> SourceKind {
    let trimmed = source.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return SourceKind::Url;
    }
    let path = Path::new(trimmed);
    if path.is_dir() {
        return SourceKind::Folder;
    }
    if path.is_file() {
        let is_zip = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("zip"))
            .unwrap_or(false);
        if is_zip {
            return SourceKind::Zip;
        }
        return SourceKind::Html;
    }
    if trimmed.contains('<') || trimmed.contains('\n') {
        return SourceKind::Html;
    }
    if lower.ends_with(".zip") {
        return SourceKind::Zip;
    }
    // Похоже на домен/ссылку без схемы — пусть ядро нормализует в https://.
    if !trimmed.contains(char::is_whitespace) && trimmed.contains('.') {
        return SourceKind::Url;
    }
    SourceKind::Html
}

fn parse_platform_name(raw: &str) -> Result<Platform, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "android" | "apk" => Ok(Platform::Android),
        "windows" | "win" | "exe" => Ok(Platform::Windows),
        "linux" | "elf" => Ok(Platform::Linux),
        "macos" | "mac" | "osx" | "darwin" | "app" => Ok(Platform::MacOs),
        other => Err(format!(
            "неизвестная платформа «{other}» (ожидается android, windows, linux или macos)"
        )),
    }
}

fn parse_platforms(raw: &[String]) -> Result<Vec<Platform>, String> {
    let mut platforms = Vec::new();
    for item in raw {
        for part in item.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let platform = parse_platform_name(part)?;
            if !platforms.contains(&platform) {
                platforms.push(platform);
            }
        }
    }
    if platforms.is_empty() {
        return Err("список платформ пуст".to_string());
    }
    Ok(platforms)
}

fn request_from_payload(payload: &BuildPayload) -> Result<BuildRequest, String> {
    let app_name = payload
        .app_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "не указано название приложения (app_name)".to_string())?
        .to_string();

    // Ядро само подставит все значения по умолчанию и сгенерирует
    // уникальный package id со случайным суффиксом.
    let mut request = new_build_request(app_name);

    if let Some(package_id) = payload.package_id.as_deref().map(str::trim) {
        if !package_id.is_empty() {
            request.package_id = package_id.to_string();
        }
    }
    let source = payload
        .source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "не указан источник (source): URL, HTML-код, ZIP-архив или папка".to_string()
        })?
        .to_string();
    request.source_kind = match payload.source_kind.as_deref().map(str::trim) {
        Some(kind) if !kind.is_empty() && !kind.eq_ignore_ascii_case("auto") => {
            parse_source_kind(kind)?
        }
        _ => detect_source_kind(&source),
    };
    request.source = source;
    if let Some(platforms) = payload.platforms.as_deref() {
        let trimmed: Vec<&str> = platforms
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !trimmed.is_empty() {
            let owned: Vec<String> = trimmed.iter().map(|s| s.to_string()).collect();
            request.platforms = parse_platforms(&owned)?;
        }
    }
    if let Some(icon) = payload.icon_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        request.icon_path = Some(icon.to_string());
    }
    if let Some(version_name) = payload.version_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        request.version_name = sanitize_version_name(version_name);
    }
    if let Some(code) = payload.version_code {
        request.version_code = code.max(1);
    }
    if let Some(v) = payload.fullscreen {
        request.fullscreen = v;
    }
    if let Some(v) = payload.allow_zoom {
        request.allow_zoom = v;
    }
    if let Some(v) = payload.pull_to_refresh {
        request.pull_to_refresh = v;
    }
    if let Some(v) = payload.allow_devtools {
        request.allow_devtools = v;
    }
    if let Some(v) = payload.pin_code.as_deref() {
        request.pin_code = v.to_string();
    }
    if let Some(v) = payload.orientation.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        request.orientation = v.to_ascii_lowercase();
    }
    if let Some(v) = payload.update_url.as_deref() {
        request.update_url = v.trim().to_string();
    }
    if let Some(v) = payload.build_mode.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        request.build_mode = BuildMode::from_str_loose(v)
            .ok_or_else(|| format!("неизвестный режим сборки «{v}» (ожидается rust_offline или babel_online)"))?;
    }
    if let Some(v) = payload.cache_dir.as_deref() {
        request.cache_dir = v.trim().to_string();
    }
    if let Some(v) = payload.camera {
        request.camera = v;
    }
    if let Some(v) = payload.microphone {
        request.microphone = v;
    }
    if let Some(v) = payload.geolocation {
        request.geolocation = v;
    }
    if let Some(v) = payload.notifications {
        request.notifications = v;
    }
    if let Some(v) = payload.window_width {
        request.window_width = v;
    }
    if let Some(v) = payload.window_height {
        request.window_height = v;
    }
    if let Some(v) = payload.window_resizable {
        request.window_resizable = v;
    }
    if let Some(v) = payload.theme_color.as_deref() {
        request.theme_color = v.to_string();
    }
    if let Some(v) = payload.background_color.as_deref() {
        request.background_color = v.to_string();
    }
    Ok(request)
}

fn find_saved_project(dir: &Path, package_id: &str) -> Option<SavedProject> {
    list_saved_projects(dir)
        .into_iter()
        .find(|project| project.request.package_id == package_id)
}

fn build_result_json(
    output_dir: &Path,
    request: &BuildRequest,
    report: &BuildReport,
) -> Result<Value, String> {
    let config_value: Value = serde_json::from_str(&report.config_json)
        .map_err(|err| format!("ядро вернуло некорректный config_json: {err}"))?;
    let package_id = config_value
        .get("package_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| request.package_id.clone());
    let project = find_saved_project(output_dir, &package_id);
    Ok(json!({
        "ok": true,
        "package_id": package_id,
        "app_name": config_value.get("app_name").cloned().unwrap_or(Value::Null),
        "version_name": config_value.get("version_name").cloned().unwrap_or(Value::Null),
        "version_code": config_value.get("version_code").cloned().unwrap_or(Value::Null),
        "output_dir": output_dir.to_string_lossy(),
        "artifacts": report.artifacts,
        "warnings": report.warnings,
        "config": config_value,
        "project": project,
    }))
}

fn cmd_build(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    if flags.get("help").is_some() {
        return Ok(json!({ "ok": true, "usage": USAGE }));
    }
    let output = flags.require("output")?;
    let payload = read_request_payload(&flags)?;
    let request = request_from_payload(&payload)?;
    let output_dir = PathBuf::from(output);

    let report = build_with_progress(&request, &output_dir, |stage, percent| {
        let _ = writeln!(std::io::stderr(), "[{percent:3}%] {stage}");
    })
    .map_err(|err| err.to_string())?;

    build_result_json(&output_dir, &request, &report)
}

// ---------------------------------------------------------------------------
// list
// ---------------------------------------------------------------------------

fn cmd_list(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let storage_dir = PathBuf::from(storage);
    let projects = list_saved_projects(&storage_dir);
    Ok(json!({
        "ok": true,
        "storage_dir": storage_dir.to_string_lossy(),
        "count": projects.len(),
        "projects": projects,
    }))
}

// ---------------------------------------------------------------------------
// update
// ---------------------------------------------------------------------------

/// Переносит ключи подписи проекта из хранилища в новую выходную папку,
/// чтобы обновление гарантированно подписалось тем же сертификатом
/// (иначе Android откажется ставить APK поверх старой версии).
fn sync_signing_keys(storage_dir: &Path, output_dir: &Path, package_id: &str) -> Result<(), String> {
    if storage_dir == output_dir {
        return Ok(());
    }
    let stem = file_stem(package_id);
    let src_dir = key_store_dir(storage_dir);
    let dst_dir = key_store_dir(output_dir);
    for ext in ["p8", "crt.der"] {
        let src = src_dir.join(format!("{stem}.{ext}"));
        if !src.is_file() {
            continue;
        }
        let bytes = fs::read(&src)
            .map_err(|err| format!("не удалось прочитать ключ подписи «{}»: {err}", src.display()))?;
        fs::create_dir_all(&dst_dir).map_err(|err| {
            format!("не удалось создать каталог ключей «{}»: {err}", dst_dir.display())
        })?;
        let dst = dst_dir.join(format!("{stem}.{ext}"));
        if dst.is_file() {
            let existing = fs::read(&dst)
                .map_err(|err| format!("не удалось прочитать «{}»: {err}", dst.display()))?;
            if existing != bytes {
                return Err(format!(
                    "в папке результатов «{}» уже лежит другой ключ подписи для {package_id} — \
                     обновление с другим ключом не встанет поверх старой версии",
                    output_dir.display()
                ));
            }
            continue;
        }
        fs::write(&dst, &bytes)
            .map_err(|err| format!("не удалось сохранить ключ подписи «{}»: {err}", dst.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
        }
    }
    Ok(())
}

fn cmd_update(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let package_id = flags.require("package-id")?.trim().to_string();
    let storage_dir = PathBuf::from(storage);

    let project = find_saved_project(&storage_dir, &package_id).ok_or_else(|| {
        let available: Vec<String> = list_saved_projects(&storage_dir)
            .into_iter()
            .map(|p| p.request.package_id)
            .collect();
        if available.is_empty() {
            format!(
                "в хранилище «{storage}» нет сохранённых проектов — сначала соберите приложение через webify_build_app"
            )
        } else {
            format!(
                "проект с package_id «{package_id}» не найден. Сохранённые проекты: {}",
                available.join(", ")
            )
        }
    })?;

    // version_code + 1, патч-версия 1.0.0 → 1.0.1, package_id и ключ
    // подписи остаются прежними.
    let mut request = prepare_update_request(&project);
    if let Some(version_name) = flags
        .get("version-name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        request.version_name = sanitize_version_name(version_name);
    }
    if let Some(raw_platforms) = flags.get("platforms") {
        let items: Vec<String> = vec![raw_platforms.to_string()];
        request.platforms = parse_platforms(&items)?;
    }

    // Куда собирать: явный --output, иначе папка прошлой сборки проекта,
    // иначе само хранилище.
    let output_dir = flags
        .get("output")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let last = project.last_output_dir.trim();
            if last.is_empty() {
                None
            } else {
                Some(PathBuf::from(last))
            }
        })
        .unwrap_or_else(|| storage_dir.clone());

    // Ключ подписи должен быть в выходной папке — переносим из хранилища.
    sync_signing_keys(&storage_dir, &output_dir, &package_id)?;

    let report = build_with_progress(&request, &output_dir, |stage, percent| {
        let _ = writeln!(std::io::stderr(), "[{percent:3}%] {stage}");
    })
    .map_err(|err| err.to_string())?;

    let mut result = build_result_json(&output_dir, &request, &report)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("updated".to_string(), json!(true));
        obj.insert("previous_version_code".to_string(), json!(project.request.version_code));
        obj.insert("previous_version_name".to_string(), json!(project.request.version_name));
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// plugins
// ---------------------------------------------------------------------------

fn cmd_plugins(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let storage_dir = PathBuf::from(storage);
    let list: Vec<PluginInfo> = plugins::list_plugins(&storage_dir);
    Ok(json!({
        "ok": true,
        "storage_dir": storage_dir.to_string_lossy(),
        "count": list.len(),
        "plugins": list,
        "plugins_dir": plugins::plugins_dir(&storage_dir).to_string_lossy(),
    }))
}

fn cmd_plugin_install(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let zip_path = flags.require("zip").or_else(|_| flags.require("path"))?;
    let storage_dir = PathBuf::from(storage);
    let info = plugins::install_plugin_zip(&storage_dir, Path::new(zip_path))
        .map_err(|err| err.to_string())?;
    Ok(json!({
        "ok": true,
        "storage_dir": storage_dir.to_string_lossy(),
        "installed": true,
        "plugin": info,
    }))
}

fn cmd_plugin_toggle(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let plugin_id = flags.require("id")?.trim().to_string();
    let raw = flags.require("enabled")?;
    let enabled = match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "enable" | "enabled" => true,
        "0" | "false" | "no" | "off" | "disable" | "disabled" => false,
        other => {
            return Err(format!(
                "некорректное значение --enabled «{other}» (ожидается true или false)"
            ))
        }
    };
    let storage_dir = PathBuf::from(storage);
    let info = plugins::set_plugin_enabled(&storage_dir, &plugin_id, enabled)
        .map_err(|err| err.to_string())?;
    Ok(json!({
        "ok": true,
        "storage_dir": storage_dir.to_string_lossy(),
        "plugin": info,
    }))
}

fn cmd_plugin_remove(args: &[String]) -> Result<Value, String> {
    let flags = Flags::parse(args)?;
    let storage = flags.require("storage")?;
    let plugin_id = flags.require("id")?.trim().to_string();
    let storage_dir = PathBuf::from(storage);
    plugins::remove_plugin(&storage_dir, &plugin_id).map_err(|err| err.to_string())?;
    Ok(json!({
        "ok": true,
        "storage_dir": storage_dir.to_string_lossy(),
        "removed": plugin_id,
    }))
}
