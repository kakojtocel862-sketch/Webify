//! Портативный Node.js LTS для десктопной сборки Vite / Google AI Studio
//! проектов. Если в системе нет `node`/`npm`, Webify предлагает скачать
//! официальный архив Node.js для текущей ОС и распаковывает его в
//! `~/.webify/runtime/node`.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

const NODE_DIST_INDEX: &str = "https://nodejs.org/dist/index.json";
const MAX_METADATA_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SHASUMS_BYTES: u64 = 2 * 1024 * 1024;

/// Состояние Node.js / npm для интерфейса.
#[derive(Debug, Clone, Serialize)]
pub struct NodeStatus {
    /// Есть ли рабочая пара node + npm (системная или портативная).
    pub available: bool,
    /// Найдены ли системные node и npm.
    pub system_available: bool,
    pub system_node: bool,
    pub system_npm: bool,
    /// Установлен ли портативный Node.js в `~/.webify/runtime/node`.
    pub portable_installed: bool,
    /// `portable`, `system` или `none`.
    pub source: String,
    pub node_path: Option<String>,
    pub npm_path: Option<String>,
    pub version: Option<String>,
    pub portable_dir: String,
    pub platform: String,
    pub arch: String,
    /// Поддерживается ли автоматическая загрузка для этой ОС/архитектуры.
    pub download_supported: bool,
}

#[derive(Debug, Clone, Serialize)]
struct NodeProgressPayload {
    stage: String,
    percent: u32,
}

fn emit_progress(app: &AppHandle, stage: &str, percent: u32) {
    let _ = app.emit(
        "webify-node-progress",
        NodeProgressPayload {
            stage: stage.to_string(),
            percent: percent.min(100),
        },
    );
}

/// Домашняя папка пользователя (Tauri API, затем переменные окружения).
fn home_dir(app: &AppHandle) -> PathBuf {
    if let Ok(dir) = app.path().home_dir() {
        return dir;
    }
    if let Some(dir) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    std::env::temp_dir()
}

pub fn portable_dir(app: &AppHandle) -> PathBuf {
    home_dir(app).join(".webify").join("runtime").join("node")
}

pub fn cache_dir(app: &AppHandle) -> PathBuf {
    home_dir(app).join(".webify").join("cache")
}

fn node_binary(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("node.exe")
    } else {
        dir.join("bin").join("node")
    }
}

fn npm_binary(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("npm.cmd")
    } else {
        dir.join("bin").join("npm")
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    #[cfg(windows)]
    let exts: Vec<String> = {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        let mut exts: Vec<String> = pathext
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        exts.push(String::new());
        exts
    };
    #[cfg(not(windows))]
    let exts: Vec<String> = vec![String::new()];

    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for ext in &exts {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn program_version(program: &Path) -> Option<String> {
    let mut command = std::process::Command::new(program);
    command.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if err.is_empty() { None } else { Some(err) }
    } else {
        Some(text)
    }
}

pub fn status(app: &AppHandle) -> NodeStatus {
    let pdir = portable_dir(app);
    let pnode = node_binary(&pdir);
    let pnpm = npm_binary(&pdir);
    let portable_installed = pnode.is_file() && pnpm.is_file();

    let system_node_path = find_in_path("node");
    let system_npm_path = find_in_path("npm");
    let system_node = system_node_path.is_some();
    let system_npm = system_npm_path.is_some();
    let system_available = system_node && system_npm;

    let (source, node_path, npm_path) = if portable_installed {
        (
            "portable".to_string(),
            Some(pnode.clone()),
            Some(pnpm.clone()),
        )
    } else if system_available {
        (
            "system".to_string(),
            system_node_path.clone(),
            system_npm_path.clone(),
        )
    } else {
        ("none".to_string(), None, None)
    };

    let version = node_path.as_deref().and_then(program_version);

    NodeStatus {
        available: portable_installed || system_available,
        system_available,
        system_node,
        system_npm,
        portable_installed,
        source,
        node_path: node_path.map(|p| p.to_string_lossy().into_owned()),
        npm_path: npm_path.map(|p| p.to_string_lossy().into_owned()),
        version,
        portable_dir: pdir.to_string_lossy().into_owned(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        download_supported: node_target().is_some(),
    }
}

/// Если портативный Node.js установлен, возвращает путь к его npm и папке
/// с node/npm, чтобы сборка использовала его вместо системного.
pub fn portable_build_tools(app: &AppHandle) -> Option<(PathBuf, PathBuf)> {
    let pdir = portable_dir(app);
    let pnode = node_binary(&pdir);
    let pnpm = npm_binary(&pdir);
    if !pnode.is_file() || !pnpm.is_file() {
        return None;
    }
    let bin_dir = pnpm.parent().map(Path::to_path_buf).unwrap_or(pdir);
    Some((pnpm, bin_dir))
}

/// Возвращает прежние значения переменных окружения, чтобы восстановить их
/// после сборки. В процессе выставляются WEBIFY_NPM и PATH с портативным Node.
pub fn apply_build_env(app: &AppHandle) -> Option<(Option<OsString>, Option<OsString>)> {
    let (npm, bin_dir) = portable_build_tools(app)?;
    let prev_npm = std::env::var_os("WEBIFY_NPM");
    let prev_path = std::env::var_os("PATH");
    std::env::set_var("WEBIFY_NPM", &npm);
    let mut dirs = vec![bin_dir];
    if let Some(path) = prev_path.as_deref() {
        dirs.extend(std::env::split_paths(path));
    }
    if let Ok(joined) = std::env::join_paths(dirs) {
        std::env::set_var("PATH", joined);
    }
    Some((prev_npm, prev_path))
}

pub fn restore_build_env(previous: Option<(Option<OsString>, Option<OsString>)>) {
    let Some((prev_npm, prev_path)) = previous else {
        return;
    };
    match prev_npm {
        Some(value) => std::env::set_var("WEBIFY_NPM", value),
        None => std::env::remove_var("WEBIFY_NPM"),
    }
    match prev_path {
        Some(value) => std::env::set_var("PATH", value),
        None => std::env::remove_var("PATH"),
    }
}

fn node_target() -> Option<(&'static str, &'static str)> {
    let os = match std::env::consts::OS {
        "linux" => "linux",
        "macos" => "darwin",
        "windows" => "win",
        _ => return None,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "arm" => "armv7l",
        _ => return None,
    };
    // Официальные сборки Node.js для Windows ARM64 есть только у новых
    // релизов; для остальных комбинаций используем стандартные имена.
    if os == "win" && arch == "armv7l" {
        return None;
    }
    Some((os, arch))
}

fn archive_name(version: &str, os: &str, arch: &str) -> String {
    let ext = if os == "win" { "zip" } else { "tar.gz" };
    format!("node-{version}-{os}-{arch}.{ext}")
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(180))
        .timeout_write(Duration::from_secs(30))
        .user_agent("Webify/0.1.32 (desktop node manager)")
        .build()
}

fn http_get_bytes(agent: &ureq::Agent, url: &str, max: u64) -> Result<Vec<u8>, String> {
    let response = agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(code, _) => format!("Сервер ответил HTTP {code} для {url}"),
        ureq::Error::Transport(transport) => format!("Ошибка сети при загрузке {url}: {transport}"),
    })?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(max + 1)
        .read_to_end(&mut body)
        .map_err(|err| format!("Не удалось прочитать ответ {url}: {err}"))?;
    if body.len() as u64 > max {
        return Err(format!("Ответ {url} превысил лимит {} МБ", max / 1024 / 1024));
    }
    Ok(body)
}

fn download_with_progress(
    app: &AppHandle,
    agent: &ureq::Agent,
    url: &str,
    stage: &str,
    from: u32,
    to: u32,
    max: u64,
) -> Result<Vec<u8>, String> {
    let response = agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(code, _) => format!("Сервер ответил HTTP {code} для {url}"),
        ureq::Error::Transport(transport) => format!("Ошибка сети при загрузке {url}: {transport}"),
    })?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0);
    let mut reader = response.into_reader();
    let mut body = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    let mut last_percent = from;
    loop {
        let read = reader
            .read(&mut chunk)
            .map_err(|err| format!("Ошибка загрузки {url}: {err}"))?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
        if body.len() as u64 > max {
            return Err(format!("Загрузка {url} превысила лимит {} МБ", max / 1024 / 1024));
        }
        if let Some(total) = total {
            let fraction = (body.len() as u64).min(total) as f64 / total as f64;
            let percent = from + ((to.saturating_sub(from)) as f64 * fraction).round() as u32;
            if percent > last_percent {
                last_percent = percent;
                emit_progress(app, stage, percent);
            }
        }
    }
    emit_progress(app, stage, to);
    Ok(body)
}

/// Скачивает последнюю LTS-версию Node.js с nodejs.org, проверяет SHA-256
/// и устанавливает в `~/.webify/runtime/node`.
pub fn install(app: &AppHandle) -> Result<NodeStatus, String> {
    let Some((os, arch)) = node_target() else {
        return Err(format!(
            "Автоматическая установка Node.js не поддерживается для {} / {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    };
    let agent = http_agent();
    emit_progress(app, "metadata", 2);

    let index_bytes = http_get_bytes(&agent, NODE_DIST_INDEX, MAX_METADATA_BYTES)
        .map_err(|err| format!("Не удалось получить список версий Node.js: {err}"))?;
    let index: Vec<serde_json::Value> = serde_json::from_slice(&index_bytes)
        .map_err(|err| format!("Некорректный ответ nodejs.org/dist/index.json: {err}"))?;
    let release = index
        .iter()
        .find(|item| match item.get("lts") {
            Some(serde_json::Value::String(_)) => true,
            Some(serde_json::Value::Bool(true)) => true,
            _ => false,
        })
        .ok_or_else(|| "В списке nodejs.org не найдено LTS-релиза".to_string())?;
    let version = release
        .get("version")
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "У LTS-релиза Node.js нет поля version".to_string())?
        .to_string();

    let file_name = archive_name(&version, os, arch);
    let base_url = format!("https://nodejs.org/dist/{version}");
    let shasums_url = format!("{base_url}/SHASUMS256.txt");
    let archive_url = format!("{base_url}/{file_name}");

    emit_progress(app, "version", 5);
    let shasums_bytes = http_get_bytes(&agent, &shasums_url, MAX_SHASUMS_BYTES)
        .map_err(|err| format!("Не удалось загрузить SHASUMS256.txt: {err}"))?;
    let shasums = String::from_utf8_lossy(&shasums_bytes);
    let expected_hash = shasums
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?;
            if name == file_name { Some(hash.to_ascii_lowercase()) } else { None }
        })
        .ok_or_else(|| format!("В SHASUMS256.txt нет хеша для {file_name}"))?;

    emit_progress(app, "download", 5);
    let archive = download_with_progress(app, &agent, &archive_url, "download", 5, 78, MAX_ARCHIVE_BYTES)
        .map_err(|err| format!("Не удалось скачать Node.js {version}: {err}"))?;

    emit_progress(app, "verify", 82);
    let actual_hash = sha256_hex(&archive);
    if actual_hash != expected_hash {
        return Err(format!(
            "Хеш архива Node.js {version} не совпал с SHASUMS256.txt (ожидалось {expected_hash}, получено {actual_hash})"
        ));
    }

    emit_progress(app, "extract", 86);
    let target = portable_dir(app);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Не удалось создать папку «{}»: {err}", parent.display()))?;
    }
    let result = if os == "win" {
        extract_zip(&archive, &target)
    } else {
        extract_tar_gz(&archive, &target)
    };
    if let Err(err) = result {
        let _ = fs::remove_dir_all(&target);
        return Err(format!("Не удалось распаковать Node.js: {err}"));
    }
    if !node_binary(&target).is_file() || !npm_binary(&target).is_file() {
        let _ = fs::remove_dir_all(&target);
        return Err("В архиве Node.js не найдены node и npm".to_string());
    }

    emit_progress(app, "done", 100);
    Ok(status(app))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest.iter() {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn nanos_suffix() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn replace_target_dir(staged: &Path, target: &Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("Некорректная папка назначения «{}»", target.display()))?;
    fs::create_dir_all(parent)
        .map_err(|err| format!("Не удалось создать «{}»: {err}", parent.display()))?;
    let tmp_target = parent.join(format!(".node-target-{}-{}", std::process::id(), nanos_suffix()));
    if tmp_target.exists() {
        let _ = fs::remove_dir_all(&tmp_target);
    }
    fs::rename(staged, &tmp_target).map_err(|err| {
        format!(
            "Не удалось подготовить папку Node.js «{}»: {err}",
            tmp_target.display()
        )
    })?;
    if target.exists() {
        fs::remove_dir_all(target).map_err(|err| {
            let _ = fs::remove_dir_all(&tmp_target);
            format!("Не удалось заменить старую папку Node.js «{}»: {err}", target.display())
        })?;
    }
    if let Err(err) = fs::rename(&tmp_target, target) {
        let _ = fs::remove_dir_all(&tmp_target);
        return Err(format!("Не удалось установить Node.js в «{}»: {err}", target.display()));
    }
    Ok(())
}

fn extract_tar_gz(bytes: &[u8], target: &Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Нет родительской папки для Node.js".to_string())?;
    let staging = parent.join(format!(".node-staging-{}-{}", std::process::id(), nanos_suffix()));
    fs::create_dir_all(&staging).map_err(|err| format!("Не удалось создать временную папку: {err}"))?;
    let result = (|| -> Result<(), String> {
        let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
        let mut archive = tar::Archive::new(decoder);
        archive
            .unpack(&staging)
            .map_err(|err| format!("ошибка tar.gz: {err}"))?;
        let mut top: Option<PathBuf> = None;
        for entry in fs::read_dir(&staging).map_err(|err| err.to_string())? {
            let entry = entry.map_err(|err| err.to_string())?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("node-") && path.is_dir() {
                top = Some(path);
                break;
            }
        }
        let top = top.ok_or_else(|| "в архиве не найдена папка node-*".to_string())?;
        replace_target_dir(&top, target)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

fn extract_zip(bytes: &[u8], target: &Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Нет родительской папки для Node.js".to_string())?;
    let staging = parent.join(format!(".node-staging-{}-{}", std::process::id(), nanos_suffix()));
    fs::create_dir_all(&staging).map_err(|err| format!("Не удалось создать временную папку: {err}"))?;
    let result = (|| -> Result<(), String> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|err| format!("ошибка zip: {err}"))?;
        for index in 0..zip.len() {
            let mut entry = zip
                .by_index(index)
                .map_err(|err| format!("ошибка чтения zip-записи: {err}"))?;
            let Some(enclosed) = entry.enclosed_name().map(|path| path.to_path_buf()) else {
                continue;
            };
            let mut components = enclosed.components();
            match components.next() {
                Some(Component::Normal(_)) => {}
                _ => continue,
            }
            let relative: PathBuf = components.collect();
            if relative.as_os_str().is_empty() {
                continue;
            }
            let out_path = staging.join(&relative);
            if entry.is_dir() {
                fs::create_dir_all(&out_path).map_err(|err| err.to_string())?;
            } else {
                if let Some(dir) = out_path.parent() {
                    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
                }
                let mut file = File::create(&out_path).map_err(|err| err.to_string())?;
                io::copy(&mut entry, &mut file).map_err(|err| err.to_string())?;
                let _ = file.flush();
            }
        }
        replace_target_dir(&staging, target)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}
