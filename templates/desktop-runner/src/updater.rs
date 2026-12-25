//! Проверка и установка обновлений desktop-раннера.
//!
//! Раннер скачивает JSON-манифест по `update.url` из `app_config.json`:
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "version_name": "1.2.0",
//!   "version_code": 12,
//!   "notes": "Что нового",
//!   "platforms": {
//!     "windows": { "url": "https://…/App.exe", "sha256": "…" },
//!     "linux":   { "url": "https://…/App-linux-x86_64", "sha256": "…" },
//!     "macos":   { "url": "https://…/App-macos.zip", "sha256": "…" }
//!   }
//! }
//! ```
//!
//! Если `version_code` больше текущего, раннер показывает оверлей с
//! предложением обновления. После согласия файл скачивается, проверяется
//! по SHA-256 (если он указан в манифесте) и заменяет приложение:
//!
//! * Windows — `.cmd`-скрипт ждёт выхода процесса, делает `move /Y` и
//!   запускает новую версию;
//! * macOS — распаковка `<slug>-macos.zip`, `sh`-скрипт ждёт выхода
//!   процесса, заменяет `.app`, снимает quarantine и открывает бандл;
//! * Linux — атомарная замена файла приложения (или AppImage) на месте,
//!   затем приложение перезапускается.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAX_MANIFEST_BYTES: u64 = 512 * 1024;
const MAX_UPDATE_BYTES: u64 = 1024 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Найденное обновление для текущей платформы.
#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version_name: String,
    pub version_code: u32,
    pub notes: String,
    /// Прямая http(s)-ссылка на файл обновления.
    pub url: String,
    /// Ожидаемый SHA-256 в нижнем регистре; пусто — не проверять.
    pub sha256: String,
}

/// Что делать после успешной установки.
#[derive(Debug, Clone)]
pub enum ApplyAction {
    /// Файл приложения уже заменён; нужно запустить его заново и выйти (Linux).
    Restart(PathBuf),
    /// Заменой займётся внешний скрипт после выхода процесса (Windows/macOS).
    Exit,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    #[serde(default)]
    schema_version: u32,
    #[serde(default)]
    version_name: String,
    #[serde(default)]
    version_code: u32,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    platforms: BTreeMap<String, PlatformEntry>,
}

#[derive(Debug, Deserialize)]
struct PlatformEntry {
    #[serde(default)]
    url: String,
    #[serde(default)]
    sha256: String,
}

/// Ключ платформы в манифесте: `windows`, `macos`, `linux` или `android`.
pub fn platform_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "android") {
        "android"
    } else {
        "linux"
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        .timeout_write(READ_TIMEOUT)
        .user_agent("WebifyUpdater/1.0")
        .build()
}

fn http_get(agent: &ureq::Agent, url: &str) -> Result<ureq::Response, String> {
    let parsed = url::Url::parse(url).map_err(|_| "Некорректная ссылка".to_string())?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => return Err("Поддерживаются только http(s)-ссылки".to_string()),
    }
    agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(code, _) => format!("Сервер ответил HTTP {code}"),
        ureq::Error::Transport(transport) => format!("Ошибка сети: {transport}"),
    })
}

/// Проверяет манифест и возвращает описание обновления, если на сервере
/// есть версия новее `current_code` для текущей платформы.
pub fn check_for_update(
    manifest_url: &str,
    current_code: u32,
) -> Result<Option<UpdateInfo>, String> {
    let agent = agent();
    let response = http_get(&agent, manifest_url)?;
    let mut raw = String::new();
    response
        .into_reader()
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(|err| format!("Не удалось прочитать манифест: {err}"))?;
    if raw.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("Манифест обновлений слишком большой".to_string());
    }

    let manifest: Manifest = serde_json::from_str(&raw)
        .map_err(|err| format!("Некорректный манифест обновлений: {err}"))?;
    // Неизвестную будущую схему не трогаем — пусть обновится вручную.
    if manifest.schema_version > 1 {
        return Ok(None);
    }
    if manifest.version_code == 0 || manifest.version_code <= current_code {
        return Ok(None);
    }
    let Some(entry) = manifest.platforms.get(platform_key()) else {
        return Ok(None);
    };
    let raw_url = entry.url.trim();
    if raw_url.is_empty() {
        return Ok(None);
    }

    // Относительную ссылку (например, просто имя файла) разрешаем
    // относительно адреса манифеста.
    let base = url::Url::parse(manifest_url)
        .map_err(|_| "Некорректная ссылка манифеста".to_string())?;
    let resolved = base
        .join(raw_url)
        .map_err(|_| "Некорректная ссылка на обновление".to_string())?;
    match resolved.scheme() {
        "http" | "https" => {}
        _ => return Err("Ссылка на обновление должна быть http(s)".to_string()),
    }

    Ok(Some(UpdateInfo {
        version_name: manifest.version_name.trim().to_string(),
        version_code: manifest.version_code,
        notes: manifest.notes.trim().to_string(),
        url: resolved.to_string(),
        sha256: entry.sha256.trim().to_ascii_lowercase(),
    }))
}

/// Скачивает обновление, проверяет SHA-256 и устанавливает его.
///
/// `on_status` вызывается из фонового потока: `"progress"` — обычный
/// статус, `"error"` — ошибка.
pub fn download_and_apply(
    info: &UpdateInfo,
    on_status: &mut dyn FnMut(&'static str, String),
) -> Result<ApplyAction, String> {
    on_status("progress", "Скачиваем обновление…".to_string());
    let agent = agent();
    let dir = prepare_download_dir()?;
    let file_name = file_name_from_url(&info.url);
    let download_path = dir.join(&file_name);

    let result = download_update(&agent, info, &download_path, on_status);
    if let Err(err) = result {
        let _ = std::fs::remove_file(&download_path);
        return Err(err);
    }

    if !info.sha256.is_empty() {
        on_status("progress", "Проверяем контрольную сумму…".to_string());
        let actual = sha256_file(&download_path)?;
        if actual != info.sha256 {
            let _ = std::fs::remove_file(&download_path);
            return Err("Контрольная сумма обновления не совпала".to_string());
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = &on_status;
        apply_windows(&download_path, &dir)?;
        Ok(ApplyAction::Exit)
    }
    #[cfg(target_os = "macos")]
    {
        apply_macos(&download_path, &dir, on_status)?;
        Ok(ApplyAction::Exit)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        apply_linux(&download_path, on_status).map(ApplyAction::Restart)
    }
}

fn prepare_download_dir() -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir()
        .join("webify-updates")
        .join(format!("{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Не удалось создать папку обновления: {err}"))?;
    Ok(dir)
}

fn file_name_from_url(url: &str) -> String {
    let candidate = url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.path_segments()
                .and_then(|mut segments| segments.next_back().map(str::to_string))
        })
        .unwrap_or_default();
    let cleaned: String = candidate
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() || cleaned.trim_matches('.').is_empty() {
        "update.bin".to_string()
    } else {
        cleaned
    }
}

fn download_update(
    agent: &ureq::Agent,
    info: &UpdateInfo,
    dest: &Path,
    on_status: &mut dyn FnMut(&'static str, String),
) -> Result<(), String> {
    let response = http_get(agent, &info.url)?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.trim().parse::<u64>().ok());
    if let Some(total) = total {
        if total > MAX_UPDATE_BYTES {
            return Err("Файл обновления слишком большой".to_string());
        }
    }

    let mut file = std::fs::File::create(dest)
        .map_err(|err| format!("Не удалось создать временный файл: {err}"))?;
    let mut reader = response.into_reader().take(MAX_UPDATE_BYTES + 1);
    let mut buf = [0u8; 64 * 1024];
    let mut written = 0u64;
    let mut last_report = 0u64;
    loop {
        let read = reader
            .read(&mut buf)
            .map_err(|err| format!("Ошибка загрузки обновления: {err}"))?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > MAX_UPDATE_BYTES {
            return Err("Файл обновления слишком большой".to_string());
        }
        file.write_all(&buf[..read])
            .map_err(|err| format!("Не удалось записать файл обновления: {err}"))?;
        if written - last_report >= 512 * 1024 {
            last_report = written;
            let text = match total {
                Some(total) if total > 0 => format!(
                    "Скачиваем обновление… {}%",
                    (written * 100 / total).min(100)
                ),
                _ => format!(
                    "Скачиваем обновление… {:.1} МБ",
                    written as f64 / (1024.0 * 1024.0)
                ),
            };
            on_status("progress", text);
        }
    }
    file.flush()
        .map_err(|err| format!("Не удалось записать файл обновления: {err}"))?;
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|err| format!("Не удалось открыть файл обновления: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|err| format!("Не удалось прочитать файл обновления: {err}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn copy_with_mode(src: &Path, dst: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::copy(src, dst)
        .map_err(|err| format!("Не удалось записать «{}»: {err}", dst.display()))?;
    std::fs::set_permissions(dst, std::fs::Permissions::from_mode(mode))
        .map_err(|err| format!("Не удалось выставить права на «{}»: {err}", dst.display()))?;
    Ok(())
}

/// На Linux обновляем сам исполняемый файл (или AppImage, если приложение
/// запущено из него) атомарным `rename` из временного файла рядом.
#[cfg(all(unix, not(target_os = "macos")))]
fn apply_linux(
    download: &Path,
    on_status: &mut dyn FnMut(&'static str, String),
) -> Result<PathBuf, String> {
    on_status("progress", "Устанавливаем обновление…".to_string());

    let target = match std::env::var("APPIMAGE") {
        Ok(appimage) if Path::new(&appimage).is_file() => PathBuf::from(appimage),
        _ => std::env::current_exe()
            .map_err(|err| format!("Не удалось определить путь приложения: {err}"))?,
    };

    let parent = target
        .parent()
        .ok_or_else(|| "Не удалось определить папку приложения".to_string())?;
    let target_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("app");
    let temp_path = parent.join(format!(".{target_name}.webify-update.tmp"));

    copy_with_mode(download, &temp_path, 0o755)?;
    if let Err(err) = std::fs::rename(&temp_path, &target) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!(
            "Не удалось заменить файл приложения «{}»: {err}",
            target.display()
        ));
    }
    let _ = std::fs::remove_file(download);
    Ok(target)
}

/// На Windows запускаем `.cmd`, который дождётся выхода процесса,
/// подменит EXE и снова его запустит.
#[cfg(target_os = "windows")]
fn apply_windows(download: &Path, dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let target = std::env::current_exe()
        .map_err(|err| format!("Не удалось определить путь приложения: {err}"))?;
    let script_path = dir.join("apply-update.cmd");
    let pid = std::process::id();
    let escape = |value: &str| value.replace('%', "%%");
    let target = escape(&target.display().to_string());
    let new_file = escape(&download.display().to_string());

    let script = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"TARGET={target}\"\r\n\
         set \"NEW={new_file}\"\r\n\
         :wait\r\n\
         tasklist /FI \"PID eq {pid}\" 2>nul | find \"{pid}\" >nul\r\n\
         if not errorlevel 1 (\r\n\
           ping -n 2 127.0.0.1 >nul\r\n\
           goto wait\r\n\
         )\r\n\
         for /L %%i in (1,1,30) do (\r\n\
           move /Y \"%NEW%\" \"%TARGET%\" >nul 2>&1 && goto done\r\n\
           ping -n 2 127.0.0.1 >nul\r\n\
         )\r\n\
         :done\r\n\
         start \"\" \"%TARGET%\"\r\n\
         del \"%~f0\" >nul 2>&1\r\n"
    );
    std::fs::write(&script_path, script)
        .map_err(|err| format!("Не удалось создать скрипт обновления: {err}"))?;

    std::process::Command::new("cmd")
        .arg("/C")
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| format!("Не удалось запустить скрипт обновления: {err}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn apply_macos(
    download: &Path,
    dir: &Path,
    on_status: &mut dyn FnMut(&'static str, String),
) -> Result<(), String> {
    on_status("progress", "Распаковываем обновление…".to_string());

    let exe = std::env::current_exe()
        .map_err(|err| format!("Не удалось определить путь приложения: {err}"))?;
    let bundle = exe
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "Не удалось найти .app-бандл приложения".to_string())?;
    if bundle.extension().and_then(|ext| ext.to_str()) != Some("app") {
        return Err("Обновление по zip поддерживается только для .app-бандла".to_string());
    }

    let extract_dir = dir.join("extracted");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|err| format!("Не удалось создать папку распаковки: {err}"))?;
    extract_zip(download, &extract_dir)?;
    let new_bundle = find_app_bundle(&extract_dir)
        .ok_or_else(|| "В архиве обновления нет .app-бандла".to_string())?;

    let script_path = dir.join("apply-update.sh");
    let pid = std::process::id();
    let old_arg = sh_quote(&bundle.display().to_string());
    let new_arg = sh_quote(&new_bundle.display().to_string());
    let dir_arg = sh_quote(&dir.display().to_string());
    let script = format!(
        "#!/bin/sh\n\
         while kill -0 {pid} 2>/dev/null; do sleep 0.2; done\n\
         rm -rf {old_arg}\n\
         mv {new_arg} {old_arg}\n\
         xattr -dr com.apple.quarantine {old_arg} >/dev/null 2>&1 || true\n\
         open {old_arg}\n\
         rm -rf {dir_arg}\n"
    );
    std::fs::write(&script_path, script)
        .map_err(|err| format!("Не удалось создать скрипт обновления: {err}"))?;

    std::process::Command::new("/bin/sh")
        .arg(&script_path)
        .spawn()
        .map_err(|err| format!("Не удалось запустить скрипт обновления: {err}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(any(target_os = "macos", test))]
fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|err| format!("Не удалось открыть архив обновления: {err}"))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| format!("Некорректный архив обновления: {err}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("Ошибка чтения архива обновления: {err}"))?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out_path = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|err| format!("Не удалось создать папку «{}»: {err}", out_path.display()))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                format!("Не удалось создать папку «{}»: {err}", parent.display())
            })?;
        }
        let mut out = std::fs::File::create(&out_path)
            .map_err(|err| format!("Не удалось создать файл «{}»: {err}", out_path.display()))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|err| format!("Не удалось распаковать «{}»: {err}", out_path.display()))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// Ищет `.app`-бандл в распакованной папке (иногда архив заворачивает
/// его в дополнительный каталог).
#[cfg(any(target_os = "macos", test))]
fn find_app_bundle(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) == Some("app") {
            return Some(path);
        }
        subdirs.push(path);
    }
    for subdir in subdirs {
        if let Some(found) = find_app_bundle(&subdir) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_file_name_from_url() {
        assert_eq!(
            file_name_from_url("https://example.com/dl/MyApp.AppImage?token=1"),
            "MyApp.AppImage"
        );
        assert_eq!(file_name_from_url("https://example.com/"), "update.bin");
        assert_eq!(
            file_name_from_url("https://example.com/a/%2e%2e/evil"),
            "evil"
        );
    }

    #[test]
    fn extracts_and_finds_app_bundle() {
        let tmp = std::env::temp_dir().join(format!(
            "webify-updater-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let src = tmp.join("src");
        std::fs::create_dir_all(src.join("Demo.app/Contents/MacOS")).unwrap();
        std::fs::write(src.join("Demo.app/Contents/MacOS/Demo"), b"#!/bin/sh\n").unwrap();

        let zip_path = tmp.join("Demo-macos.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o755);
        writer
            .start_file("Demo.app/Contents/MacOS/Demo", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer.finish().unwrap();

        let dest = tmp.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        extract_zip(&zip_path, &dest).unwrap();
        let found = find_app_bundle(&dest).unwrap();
        assert_eq!(found.file_name().unwrap(), "Demo.app");
        let exe = found.join("Contents/MacOS/Demo");
        assert!(exe.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&exe).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
