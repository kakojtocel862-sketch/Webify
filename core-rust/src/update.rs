//! Манифест обновлений собранных приложений (`webify-update.json`).
//!
//! Формат един для Android и desktop-раннеров:
//!
//! ```json
//! {
//!   "schema_version": 1,
//!   "version_name": "1.2.0",
//!   "version_code": 12,
//!   "notes": "",
//!   "platforms": {
//!     "android": { "url": "MyApp.apk", "sha256": "…" },
//!     "windows": { "url": "MyApp.exe", "sha256": "…" },
//!     "linux":   { "url": "MyApp-linux-x86_64", "sha256": "…" },
//!     "macos":   { "url": "MyApp-macos.zip", "sha256": "…" }
//!   }
//! }
//! ```
//!
//! Ядро пишет такой файл в папку результатов, когда в запросе задан
//! `update_url`. В `url` платформ подставляются имена собранных файлов —
//! перед публикацией их нужно заменить на прямые ссылки хостинга и
//! выложить сам манифест по адресу `update_url`. Для macOS рядом
//! собирается `<slug>-macos.zip` с бандлом `.app`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::config::AppConfig;
use crate::error::{Result, WebifyError};
use crate::types::{BuildArtifact, Platform};

/// Имя файла манифеста в папке результатов.
pub const UPDATE_MANIFEST_FILE: &str = "webify-update.json";
/// Версия схемы манифеста.
pub const UPDATE_MANIFEST_SCHEMA: u32 = 1;

/// Запись манифеста об одном файле платформы.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePlatformEntry {
    /// Прямая ссылка на файл обновления (или имя файла в заготовке).
    pub url: String,
    /// SHA-256 файла в hex; если не задан — целостность не проверяется.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
}

/// Манифест обновлений (та же структура, что читают раннеры).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub version_name: String,
    pub version_code: u32,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub platforms: BTreeMap<String, UpdatePlatformEntry>,
}

/// SHA-256 байтов в нижнем hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    to_hex(&hasher.finalize())
}

/// SHA-256 файла (потоково, чтобы не читать большие файлы целиком в память).
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось открыть «{}» для подсчёта SHA-256: {err}",
            path.display()
        ))
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось прочитать «{}»: {err}",
                path.display()
            ))
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(to_hex(&hasher.finalize()))
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Пишет `webify-update.json` в папку результатов. Для macOS заодно
/// упаковывает `.app`-бандл в `<slug>-macos.zip`, чтобы обновление можно
/// было скачать одним файлом.
pub fn write_update_manifest(
    output_dir: &Path,
    config: &AppConfig,
    artifacts: &[BuildArtifact],
    slug: &str,
) -> Result<PathBuf> {
    let mut platforms: BTreeMap<String, UpdatePlatformEntry> = BTreeMap::new();

    for artifact in artifacts {
        let key = artifact.platform.as_str().to_string();
        let path = Path::new(&artifact.path);
        match artifact.platform {
            Platform::MacOs => {
                if !path.is_dir() {
                    return Err(WebifyError::build(format!(
                        "Для манифеста обновлений ожидался .app-бандл «{}»",
                        path.display()
                    )));
                }
                let zip_name = format!("{slug}-macos.zip");
                let zip_path = output_dir.join(&zip_name);
                zip_app_bundle(path, &zip_path)?;
                platforms.insert(
                    key,
                    UpdatePlatformEntry {
                        url: zip_name,
                        sha256: sha256_file(&zip_path)?,
                    },
                );
            }
            _ => {
                if !path.is_file() {
                    return Err(WebifyError::build(format!(
                        "Для манифеста обновлений не найден артефакт «{}»",
                        path.display()
                    )));
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| artifact.display_name.clone());
                platforms.insert(
                    key,
                    UpdatePlatformEntry {
                        url: name,
                        sha256: sha256_file(path)?,
                    },
                );
            }
        }
    }

    let manifest = UpdateManifest {
        schema_version: UPDATE_MANIFEST_SCHEMA,
        version_name: config.version_name.clone(),
        version_code: config.version_code,
        // Заметки о версии заполняет автор приложения перед публикацией.
        notes: String::new(),
        platforms,
    };

    let mut json = serde_json::to_string_pretty(&manifest).map_err(|err| {
        WebifyError::build(format!("Не удалось собрать манифест обновлений: {err}"))
    })?;
    json.push('\n');

    let path = output_dir.join(UPDATE_MANIFEST_FILE);
    fs::write(&path, json).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })?;
    Ok(path)
}

/// Упаковывает `.app`-бандл (или любую папку) в ZIP с корневой папкой
/// внутри архива: `<Имя>.app/Contents/…`.
fn zip_app_bundle(bundle_dir: &Path, zip_path: &Path) -> Result<()> {
    let root_name = bundle_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "App.app".to_string());

    let mut files: Vec<PathBuf> = Vec::new();
    collect_files(bundle_dir, &mut files)?;
    files.sort();

    let file = fs::File::create(zip_path).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать «{}»: {err}",
            zip_path.display()
        ))
    })?;
    let mut writer = ZipWriter::new(file);

    for path in files {
        let rel = path
            .strip_prefix(bundle_dir)
            .map_err(|_| WebifyError::build("Файл вне .app-бандла"))?;
        let rel_unix = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let entry_name = format!("{root_name}/{rel_unix}");

        let meta = fs::metadata(&path).map_err(|err| {
            WebifyError::Io(format!("Не удалось прочитать «{}»: {err}", path.display()))
        })?;
        let mut options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            options = options.unix_permissions(meta.permissions().mode() & 0o777);
        }
        let _ = meta;

        let mut src = fs::File::open(&path).map_err(|err| {
            WebifyError::Io(format!("Не удалось открыть «{}»: {err}", path.display()))
        })?;
        writer
            .start_file(entry_name.as_str(), options)
            .map_err(|err| WebifyError::build(format!("ZIP: {err}")))?;
        std::io::copy(&mut src, &mut writer)
            .map_err(|err| WebifyError::Io(err.to_string()))?;
    }

    let mut file = writer
        .finish()
        .map_err(|err| WebifyError::build(format!("ZIP: {err}")))?;
    file.flush()
        .map_err(|err| WebifyError::Io(err.to_string()))?;
    Ok(())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(dir).map_err(|err| {
        WebifyError::Io(format!("Не удалось прочитать папку «{}»: {err}", dir.display()))
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn writes_manifest_for_artifacts() {
        let tmp = std::env::temp_dir().join(format!(
            "webify-update-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();

        // APK-заглушка и .app-бандл.
        let apk = tmp.join("Demo.apk");
        fs::write(&apk, b"apk-bytes").unwrap();
        let app = tmp.join("Demo.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        fs::write(app.join("Contents/Info.plist"), b"<plist/>").unwrap();
        fs::write(app.join("Contents/MacOS/Demo"), b"#!/bin/sh\n").unwrap();

        let mut config = AppConfig::default();
        config.app_name = "Demo".into();
        config.version_name = "1.2.0".into();
        config.version_code = 12;

        let artifacts = vec![
            BuildArtifact {
                platform: Platform::Android,
                path: apk.to_string_lossy().into_owned(),
                size_bytes: 9,
                display_name: "Demo.apk".into(),
            },
            BuildArtifact {
                platform: Platform::MacOs,
                path: app.to_string_lossy().into_owned(),
                size_bytes: 0,
                display_name: "Demo.app".into(),
            },
        ];

        let manifest_path = write_update_manifest(&tmp, &config, &artifacts, "Demo").unwrap();
        assert_eq!(manifest_path.file_name().unwrap(), UPDATE_MANIFEST_FILE);

        let raw = fs::read_to_string(&manifest_path).unwrap();
        let manifest: UpdateManifest = serde_json::from_str(&raw).unwrap();
        assert_eq!(manifest.version_code, 12);
        assert_eq!(manifest.version_name, "1.2.0");
        assert_eq!(manifest.platforms["android"].url, "Demo.apk");
        assert_eq!(manifest.platforms["android"].sha256, sha256_hex(b"apk-bytes"));
        assert_eq!(manifest.platforms["macos"].url, "Demo-macos.zip");

        // ZIP для macOS существует, содержит .app и его SHA-256 сходится.
        let zip_path = tmp.join("Demo-macos.zip");
        assert!(zip_path.is_file());
        assert_eq!(
            manifest.platforms["macos"].sha256,
            sha256_file(&zip_path).unwrap()
        );
        let mut archive =
            zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"Demo.app/Contents/Info.plist".to_string()));
        assert!(names.contains(&"Demo.app/Contents/MacOS/Demo".to_string()));

        let _ = fs::remove_dir_all(&tmp);
    }
}
