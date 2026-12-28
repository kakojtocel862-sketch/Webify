//! Плагины Webify: установка ZIP-пакетов с `plugin.json`, хранение в
//! `<storage>/.webify/plugins/` и внедрение включённых плагинов в
//! `index.html` во время сборки.
//!
//! Встроенные плагины (`ai-studio-fixer`, `eruda-devtools`) вшиты в ядро и
//! материализуются в хранилище при первом обращении. Состояние включения
//! хранится в `<storage>/.webify/plugins/state.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipArchive;

use crate::error::{Result, WebifyError};
use crate::source::ExtractedSource;

const MAX_PLUGIN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLUGIN_FILES: usize = 2000;

/// Публичное описание плагина (UniFFI + JSON CLI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub builtin: bool,
    pub has_css: bool,
    pub has_js: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PluginManifest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    css: String,
    #[serde(default)]
    js: String,
    #[serde(default)]
    settings: Value,
}

impl Default for PluginManifest {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            version: String::new(),
            description: String::new(),
            author: String::new(),
            css: String::new(),
            js: String::new(),
            settings: Value::Null,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PluginState {
    #[serde(default)]
    enabled: BTreeMap<String, bool>,
}

struct BuiltinPlugin {
    id: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

const BUILTINS: &[BuiltinPlugin] = &[
    BuiltinPlugin {
        id: "ai-studio-fixer",
        files: &[
            (
                "plugin.json",
                include_bytes!("../assets/plugins/ai-studio-fixer/plugin.json"),
            ),
            (
                "ai-studio-fixer.css",
                include_bytes!("../assets/plugins/ai-studio-fixer/ai-studio-fixer.css"),
            ),
            (
                "ai-studio-fixer.js",
                include_bytes!("../assets/plugins/ai-studio-fixer/ai-studio-fixer.js"),
            ),
        ],
    },
    BuiltinPlugin {
        id: "eruda-devtools",
        files: &[
            (
                "plugin.json",
                include_bytes!("../assets/plugins/eruda-devtools/plugin.json"),
            ),
            (
                "eruda.min.js",
                include_bytes!("../assets/plugins/eruda-devtools/eruda.min.js"),
            ),
        ],
    },
];

fn is_builtin(id: &str) -> bool {
    BUILTINS.iter().any(|plugin| plugin.id == id)
}

/// Папка `.webify/plugins` внутри хранилища/папки результатов.
pub fn plugins_dir(storage_dir: &Path) -> PathBuf {
    storage_dir.join(".webify").join("plugins")
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

fn load_state(dir: &Path) -> PluginState {
    let raw = match fs::read_to_string(state_path(dir)) {
        Ok(raw) => raw,
        Err(_) => return PluginState::default(),
    };
    serde_json::from_str::<PluginState>(&raw).unwrap_or_default()
}

fn save_state(dir: &Path, state: &PluginState) -> Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(state)?;
    let tmp = state_path(dir).with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes())?;
    if state_path(dir).exists() {
        let _ = fs::remove_file(state_path(dir));
    }
    fs::rename(&tmp, state_path(dir))?;
    Ok(())
}

fn valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Безопасный относительный путь внутри плагина (без `..`, абсолютных
/// путей, обратных слэшей и двоеточий).
pub fn is_safe_plugin_path(raw: &str) -> bool {
    let rel = raw.trim().replace('\\', "/");
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\0') || rel.contains(':') {
        return false;
    }
    rel.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

fn normalise_zip_name(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut rest: &str = replaced.as_str();
    loop {
        if let Some(next) = rest.strip_prefix("./") {
            rest = next;
        } else if let Some(next) = rest.strip_prefix('/') {
            rest = next;
        } else {
            return rest.to_string();
        }
    }
}

fn ensure_builtins(dir: &Path) -> Result<()> {
    for plugin in BUILTINS {
        let plugin_dir = dir.join(plugin.id);
        for &(name, bytes) in plugin.files {
            let target = plugin_dir.join(name);
            let needs_write = match fs::read(&target) {
                Ok(existing) => existing != bytes,
                Err(_) => true,
            };
            if needs_write {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&target, bytes)?;
            }
        }
    }
    Ok(())
}

fn read_manifest(path: &Path) -> Result<PluginManifest> {
    let raw = fs::read_to_string(path)
        .map_err(|err| WebifyError::Io(format!("Не удалось прочитать «{}»: {err}", path.display())))?;
    let mut manifest: PluginManifest = serde_json::from_str(&raw)
        .map_err(|err| WebifyError::invalid(format!("Некорректный plugin.json: {err}")))?;
    manifest.id = manifest.id.trim().to_string();
    manifest.name = manifest.name.trim().to_string();
    manifest.version = manifest.version.trim().to_string();
    manifest.description = manifest.description.trim().to_string();
    manifest.author = manifest.author.trim().to_string();
    manifest.css = manifest.css.trim().to_string();
    manifest.js = manifest.js.trim().to_string();
    if manifest.id.is_empty() || !valid_plugin_id(&manifest.id) {
        return Err(WebifyError::invalid(format!(
            "plugin.json: id «{}» должен состоять из a-z, 0-9, «-» и «_»",
            manifest.id
        )));
    }
    if manifest.name.is_empty() {
        manifest.name = manifest.id.clone();
    }
    if manifest.version.is_empty() {
        manifest.version = "1.0.0".to_string();
    }
    for (label, value) in [("css", &manifest.css), ("js", &manifest.js)] {
        if !value.is_empty() && !is_safe_plugin_path(value) {
            return Err(WebifyError::invalid(format!(
                "plugin.json: недопустимый путь в поле {label}: «{value}»"
            )));
        }
    }
    Ok(manifest)
}

fn plugin_info(dir: &Path, manifest: &PluginManifest, enabled: bool) -> PluginInfo {
    let plugin_dir = dir.join(&manifest.id);
    PluginInfo {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        author: manifest.author.clone(),
        enabled,
        builtin: is_builtin(&manifest.id),
        has_css: !manifest.css.is_empty() && plugin_dir.join(&manifest.css).is_file(),
        has_js: !manifest.js.is_empty() && plugin_dir.join(&manifest.js).is_file(),
    }
}

fn info_for_id(dir: &Path, id: &str, state: &PluginState) -> Result<PluginInfo> {
    let plugin_dir = dir.join(id);
    let manifest = read_manifest(&plugin_dir.join("plugin.json"))?;
    let enabled = state.enabled.get(id).copied().unwrap_or(false);
    Ok(plugin_info(dir, &manifest, enabled))
}

/// Список плагинов: встроенные (материализованные в `.webify/plugins`)
/// и установленные пользователем. По умолчанию встроенные выключены.
pub fn list_plugins(storage_dir: &Path) -> Vec<PluginInfo> {
    let dir = plugins_dir(storage_dir);
    if ensure_builtins(&dir).is_err() {
        return Vec::new();
    }
    let state = load_state(&dir);
    let mut out = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("plugin.json");
        if !manifest_path.is_file() {
            continue;
        }
        let Ok(manifest) = read_manifest(&manifest_path) else {
            continue;
        };
        let enabled = state.enabled.get(&manifest.id).copied().unwrap_or(false);
        out.push(plugin_info(&dir, &manifest, enabled));
    }
    // Встроенные — первыми, затем пользовательские по алфавиту.
    out.sort_by(|a, b| {
        let rank = |info: &PluginInfo| -> u8 {
            if info.id == "ai-studio-fixer" {
                0
            } else if info.id == "eruda-devtools" {
                1
            } else if info.builtin {
                2
            } else {
                3
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Включает или выключает плагин и сохраняет выбор в `state.json`.
pub fn set_plugin_enabled(storage_dir: &Path, plugin_id: &str, enabled: bool) -> Result<PluginInfo> {
    let id = plugin_id.trim();
    if !valid_plugin_id(id) {
        return Err(WebifyError::invalid(format!("Некорректный id плагина: «{id}»")));
    }
    let dir = plugins_dir(storage_dir);
    ensure_builtins(&dir)?;
    if !dir.join(id).join("plugin.json").is_file() {
        return Err(WebifyError::invalid(format!("Плагин «{id}» не установлен")));
    }
    let mut state = load_state(&dir);
    state.enabled.insert(id.to_string(), enabled);
    save_state(&dir, &state)?;
    info_for_id(&dir, id, &state)
}

/// Удаляет пользовательский плагин (встроенные удалить нельзя).
pub fn remove_plugin(storage_dir: &Path, plugin_id: &str) -> Result<()> {
    let id = plugin_id.trim();
    if !valid_plugin_id(id) {
        return Err(WebifyError::invalid(format!("Некорректный id плагина: «{id}»")));
    }
    if is_builtin(id) {
        return Err(WebifyError::invalid(format!(
            "Встроенный плагин «{id}» нельзя удалить — его можно только выключить"
        )));
    }
    let dir = plugins_dir(storage_dir);
    let plugin_dir = dir.join(id);
    if !plugin_dir.is_dir() {
        return Err(WebifyError::invalid(format!("Плагин «{id}» не установлен")));
    }
    fs::remove_dir_all(&plugin_dir)?;
    let mut state = load_state(&dir);
    state.enabled.remove(id);
    save_state(&dir, &state)?;
    Ok(())
}

/// Устанавливает ZIP-архив с `plugin.json` в `.webify/plugins/<id>/`.
///
/// `plugin.json` может лежать в корне архива или внутри одной корневой
/// папки. Плагин включается автоматически после установки.
pub fn install_plugin_zip(storage_dir: &Path, zip_path: &Path) -> Result<PluginInfo> {
    let raw = fs::read(zip_path).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось прочитать ZIP плагина «{}»: {err}",
            zip_path.display()
        ))
    })?;
    let mut archive = ZipArchive::new(Cursor::new(raw))
        .map_err(|err| WebifyError::invalid(format!("ZIP плагина повреждён: {err}")))?;

    // Ищем plugin.json (в корне или в единственной корневой папке).
    let mut manifest_index: Option<usize> = None;
    let mut base_prefix = String::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| WebifyError::invalid(format!("Повреждённая запись ZIP: {err}")))?;
        let name = normalise_zip_name(entry.name());
        if name == "plugin.json" {
            manifest_index = Some(index);
            base_prefix = String::new();
            break;
        }
        if let Some(prefix) = name.strip_suffix("/plugin.json") {
            if !prefix.is_empty() && !prefix.contains('/') {
                manifest_index = Some(index);
                base_prefix = format!("{prefix}/");
                break;
            }
        }
    }
    let manifest_index = manifest_index
        .ok_or_else(|| WebifyError::invalid("В ZIP нет plugin.json в корне архива"))?;

    let manifest_bytes = {
        let mut entry = archive
            .by_index(manifest_index)
            .map_err(|err| WebifyError::invalid(format!("Повреждённая запись ZIP: {err}")))?;
        if entry.size() > 1024 * 1024 {
            return Err(WebifyError::invalid("plugin.json слишком большой"));
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        bytes
    };
    let manifest_raw = String::from_utf8(manifest_bytes)
        .map_err(|_| WebifyError::invalid("plugin.json должен быть в UTF-8"))?;
    let manifest: PluginManifest = serde_json::from_str(&manifest_raw)
        .map_err(|err| WebifyError::invalid(format!("Некорректный plugin.json: {err}")))?;
    let id = manifest.id.trim().to_string();
    if id.is_empty() || !valid_plugin_id(&id) {
        return Err(WebifyError::invalid(format!(
            "plugin.json: недопустимый id «{}»",
            manifest.id
        )));
    }
    if is_builtin(&id) {
        return Err(WebifyError::invalid(format!(
            "Плагин «{id}» встроен в Webify — установить его поверх нельзя"
        )));
    }

    let dir = plugins_dir(storage_dir);
    fs::create_dir_all(&dir)?;
    let temp_dir = dir.join(format!(".install-{}-{}", id, std::process::id()));
    if temp_dir.exists() {
        fs::remove_dir_all(&temp_dir)?;
    }
    fs::create_dir_all(&temp_dir)?;

    let mut total_bytes: u64 = 0;
    let mut file_count = 0usize;
    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(err) => {
                let _ = fs::remove_dir_all(&temp_dir);
                return Err(WebifyError::invalid(format!("Повреждённая запись ZIP: {err}")));
            }
        };
        let name = normalise_zip_name(entry.name());
        if name.is_empty() || name.ends_with('/') {
            continue;
        }
        let Some(rest) = name.strip_prefix(&base_prefix) else {
            continue;
        };
        if rest.is_empty() || !is_safe_plugin_path(rest) {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::invalid(format!(
                "Небезопасный путь в ZIP плагина: «{name}»"
            )));
        }
        file_count += 1;
        if file_count > MAX_PLUGIN_FILES {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::invalid("Слишком много файлов в плагине"));
        }
        let target = temp_dir.join(rest);
        if let Some(parent) = target.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                let _ = fs::remove_dir_all(&temp_dir);
                return Err(WebifyError::Io(err.to_string()));
            }
        }
        let mut data = Vec::with_capacity(entry.size().min(4 * 1024 * 1024) as usize);
        if let Err(err) = entry.read_to_end(&mut data) {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::Io(err.to_string()));
        }
        total_bytes = total_bytes.saturating_add(data.len() as u64);
        if total_bytes > MAX_PLUGIN_BYTES {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::invalid("Плагин больше 64 МБ"));
        }
        if let Err(err) = fs::write(&target, data) {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::Io(err.to_string()));
        }
    }

    // Проверяем, что указанные в манифесте файлы действительно есть.
    let parsed = match read_manifest(&temp_dir.join("plugin.json")) {
        Ok(parsed) => parsed,
        Err(err) => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(err);
        }
    };
    for (label, rel) in [("css", &parsed.css), ("js", &parsed.js)] {
        if !rel.is_empty() && !temp_dir.join(rel).is_file() {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::invalid(format!(
                "В плагине не найден файл {label} «{rel}»"
            )));
        }
    }

    let dest = dir.join(&id);
    if dest.exists() {
        if let Err(err) = fs::remove_dir_all(&dest) {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(WebifyError::Io(err.to_string()));
        }
    }
    if let Err(err) = fs::rename(&temp_dir, &dest) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(WebifyError::Io(err.to_string()));
    }

    let mut state = load_state(&dir);
    state.enabled.insert(id.clone(), true);
    save_state(&dir, &state)?;
    info_for_id(&dir, &id, &state)
}

fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_script_text(value: &str) -> String {
    value
        .replace("</script", "<\\/script")
        .replace("</SCRIPT", "<\\/SCRIPT")
}

fn escape_style_text(value: &str) -> String {
    value
        .replace("</style", "<\\/style")
        .replace("</STYLE", "<\\/STYLE")
}

fn insert_before_last_case_insensitive(html: &mut String, needle: &str, addition: &str) -> bool {
    if addition.is_empty() {
        return true;
    }
    let lower = html.to_ascii_lowercase();
    if let Some(pos) = lower.rfind(needle) {
        html.insert_str(pos, addition);
        return true;
    }
    false
}

/// Внедряет все включённые плагины в HTML-точку входа исходников.
///
/// CSS добавляется перед `</head>`, настройки и JS — перед `</body>`.
/// Возвращает список предупреждений (их стоит показать в отчёте сборки).
pub fn inject_into_source(source: &mut ExtractedSource, storage_dir: &Path) -> Vec<String> {
    let mut warnings = Vec::new();
    let dir = plugins_dir(storage_dir);
    if let Err(err) = ensure_builtins(&dir) {
        warnings.push(format!("Не удалось подготовить плагины: {err}"));
        return warnings;
    }
    let plugins = list_plugins(storage_dir);
    let mut head_extra = String::new();
    let mut body_extra = String::new();
    let mut applied = 0usize;

    for info in plugins.into_iter().filter(|plugin| plugin.enabled) {
        let plugin_dir = dir.join(&info.id);
        let manifest = match read_manifest(&plugin_dir.join("plugin.json")) {
            Ok(manifest) => manifest,
            Err(err) => {
                warnings.push(format!("Плагин «{}» пропущен: {err}", info.id));
                continue;
            }
        };
        let settings = if manifest.settings.is_null() {
            serde_json::json!({})
        } else {
            manifest.settings.clone()
        };
        let settings_json = serde_json::to_string(&settings).unwrap_or_else(|_| "{}".to_string());
        let id_attr = escape_attr(&info.id);
        let name_json = serde_json::to_string(&info.name)
            .unwrap_or_else(|_| "\"\"".into())
            .replace("</", "<\\/");
        let version_json = serde_json::to_string(&info.version)
            .unwrap_or_else(|_| "\"\"".into())
            .replace("</", "<\\/");
        let settings_json = settings_json.replace("</", "<\\/");
        body_extra.push_str(&format!(
            "<script data-webify-plugin-settings=\"{id_attr}\">(function(){{window.__WEBIFY_PLUGINS__=window.__WEBIFY_PLUGINS__||[];window.__WEBIFY_PLUGINS__.push({{\"id\":\"{}\",\"name\":{},\"version\":{},\"settings\":{}}});}})();</script>\n",
            escape_script_text(&info.id),
            name_json,
            version_json,
            settings_json
        ));

        if !manifest.css.is_empty() {
            match fs::read_to_string(plugin_dir.join(&manifest.css)) {
                Ok(css) => {
                    head_extra.push_str(&format!(
                        "<style data-webify-plugin=\"{id_attr}\">\n{}\n</style>\n",
                        escape_style_text(&css)
                    ));
                }
                Err(err) => warnings.push(format!(
                    "Плагин «{}»: не удалось прочитать CSS «{}»: {err}",
                    info.id, manifest.css
                )),
            }
        }
        if !manifest.js.is_empty() {
            match fs::read_to_string(plugin_dir.join(&manifest.js)) {
                Ok(js) => {
                    body_extra.push_str(&format!(
                        "<script data-webify-plugin=\"{id_attr}\">\n{}\n</script>\n",
                        escape_script_text(&js)
                    ));
                }
                Err(err) => warnings.push(format!(
                    "Плагин «{}»: не удалось прочитать JS «{}»: {err}",
                    info.id, manifest.js
                )),
            }
        }
        applied += 1;
    }

    if applied == 0 {
        return warnings;
    }

    let entry = if source.entry.trim().is_empty() {
        "index.html".to_string()
    } else {
        source.entry.trim().to_string()
    };
    let key = if source.files.contains_key(&entry) {
        Some(entry.clone())
    } else {
        source
            .files
            .keys()
            .find(|name| name.eq_ignore_ascii_case("index.html"))
            .cloned()
            .or_else(|| {
                source
                    .files
                    .keys()
                    .find(|name| name.to_ascii_lowercase().ends_with(".html"))
                    .cloned()
            })
    };
    let Some(key) = key else {
        warnings.push(format!(
            "Плагины включены, но точка входа «{entry}» не найдена среди HTML-файлов"
        ));
        return warnings;
    };
    let Some(bytes) = source.files.get(&key) else {
        return warnings;
    };
    let Ok(mut html) = String::from_utf8(bytes.clone()) else {
        warnings.push(format!("Файл «{key}» не в UTF-8 — плагины не внедрены"));
        return warnings;
    };

    if !head_extra.is_empty() && !insert_before_last_case_insensitive(&mut html, "</head>", &head_extra) {
        html.insert_str(0, &head_extra);
    }
    if !body_extra.is_empty() && !insert_before_last_case_insensitive(&mut html, "</body>", &body_extra) {
        html.push_str(&body_extra);
    }
    source.files.insert(key, html.into_bytes());
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "webify-plugins-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn source_with_index() -> ExtractedSource {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            b"<!doctype html><html><head><title>x</title></head><body><h1>x</h1></body></html>"
                .to_vec(),
        );
        ExtractedSource {
            kind: crate::types::SourceKind::Folder,
            launch_mode: "local".into(),
            start_url: String::new(),
            entry: "index.html".into(),
            files,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn builtins_are_listed_and_toggleable() {
        let dir = temp_dir("builtin");
        let list = list_plugins(&dir);
        assert!(list.iter().any(|p| p.id == "ai-studio-fixer" && p.builtin && !p.enabled));
        assert!(list.iter().any(|p| p.id == "eruda-devtools" && p.builtin && !p.enabled));
        let toggled = set_plugin_enabled(&dir, "ai-studio-fixer", true).unwrap();
        assert!(toggled.enabled);
        let again = list_plugins(&dir);
        assert!(again.iter().any(|p| p.id == "ai-studio-fixer" && p.enabled));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn injection_inserts_css_js_and_settings() {
        let dir = temp_dir("inject");
        set_plugin_enabled(&dir, "ai-studio-fixer", true).unwrap();
        let mut source = source_with_index();
        let warnings = inject_into_source(&mut source, &dir);
        assert!(warnings.is_empty(), "{warnings:?}");
        let html = String::from_utf8(source.files.get("index.html").unwrap().clone()).unwrap();
        assert!(html.contains("data-webify-plugin=\"ai-studio-fixer\""));
        assert!(html.contains("window.__WEBIFY_PLUGINS__"));
        assert!(html.contains("data-webify-plugin-settings=\"ai-studio-fixer\""));
        assert!(html.find("</style>").unwrap() < html.find("</head>").unwrap());
        assert!(html.find("</script>").unwrap() < html.find("</body>").unwrap());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn installs_custom_zip_plugin() {
        let dir = temp_dir("zip");
        let zip_path = dir.join("my-plugin.zip");
        {
            let mut writer = ZipWriter::new(fs::File::create(&zip_path).unwrap());
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            writer.start_file("my-plugin/plugin.json", opts).unwrap();
            writer
                .write_all(
                    br#"{"id":"my-plugin","name":"My Plugin","version":"1.0.0","js":"p.js"}"#,
                )
                .unwrap();
            writer.start_file("my-plugin/p.js", opts).unwrap();
            writer.write_all(b"window.__myPlugin = true;").unwrap();
            writer.finish().unwrap();
        }
        let info = install_plugin_zip(&dir, &zip_path).unwrap();
        assert_eq!(info.id, "my-plugin");
        assert!(info.enabled);
        assert!(info.has_js);
        assert!(dir.join(".webify/plugins/my-plugin/p.js").is_file());
        set_plugin_enabled(&dir, "my-plugin", true).unwrap();
        let mut source = source_with_index();
        inject_into_source(&mut source, &dir);
        let html = String::from_utf8(source.files.get("index.html").unwrap().clone()).unwrap();
        assert!(html.contains("window.__myPlugin = true;"));
        remove_plugin(&dir, "my-plugin").unwrap();
        assert!(!dir.join(".webify/plugins/my-plugin").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
