//! ZIP-оверлей для desktop-раннеров (Windows / Linux / macOS).
//!
//! Формат:
//! ```text
//! [ ZIP-байты ][ zip_len: u64 LE ][ b"WEBIFY_ZIP_OVERLAY" ]
//! ```
//! Внутри ZIP:
//!   * `app_config.json`          — конфигурация приложения;
//!   * `www/<путь>`               — файлы сайта;
//!   * `icon.rgba`                — `"WICN"` + width u32 LE + height u32 LE + RGBA8.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::Result;
use crate::icon::IconRgba;

pub const OVERLAY_MAGIC: &[u8; 18] = b"WEBIFY_ZIP_OVERLAY";
/// Длина хвоста `[zip_len u64][magic 18]`.
pub const OVERLAY_TRAILER_LEN: usize = 8 + 18;
/// Маркер начала `icon.rgba`.
pub const ICON_RGBA_MAGIC: &[u8; 4] = b"WICN";

fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\0') || rel.contains('\\') {
        return false;
    }
    rel.split('/').all(|seg| {
        !seg.is_empty() && seg != "." && seg != ".." && !seg.contains(':')
    })
}

/// Сжимать ли файл в оверлее. Уже сжатые форматы (изображения, медиа,
/// шрифты, архивы) храним как есть, чтобы не тратить время и место.
fn should_store(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let Some(ext) = lower.rsplit('.').next() else {
        return false;
    };
    if !lower.contains('.') {
        return false;
    }
    matches!(
        ext,
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "ico"
            | "avif"
            | "mp3"
            | "m4a"
            | "ogg"
            | "oga"
            | "flac"
            | "aac"
            | "mp4"
            | "m4v"
            | "webm"
            | "mov"
            | "ogv"
            | "woff"
            | "woff2"
            | "zip"
            | "gz"
            | "br"
            | "pdf"
            | "glb"
    )
}

/// Собирает ZIP-оверлей из конфигурации, файлов сайта и иконки.
pub fn build_overlay_zip(
    config_json: &str,
    files: &BTreeMap<String, Vec<u8>>,
    icon: &IconRgba,
) -> Result<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));

    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o644);

    writer.start_file("app_config.json", deflated)?;
    writer.write_all(config_json.as_bytes())?;

    for (rel, data) in files {
        if !is_safe_rel_path(rel) {
            continue;
        }
        let options = if should_store(rel) {
            stored.with_alignment(4)
        } else {
            deflated
        };
        writer.start_file(format!("www/{rel}"), options)?;
        writer.write_all(data)?;
    }

    // Если вдруг пришла иконка неожиданного размера — подстрахуемся
    // дефолтной, чтобы раннер всегда получил согласованный icon.rgba.
    let fallback_icon;
    let icon_to_write: &IconRgba =
        if icon.rgba.len() == (icon.width as usize) * (icon.height as usize) * 4 {
            icon
        } else {
            fallback_icon = IconRgba::from_png_bytes(crate::icon::DEFAULT_ICON_PNG)
                .unwrap_or(IconRgba {
                    width: 1,
                    height: 1,
                    rgba: vec![0, 0, 0, 0],
                });
            &fallback_icon
        };

    writer.start_file("icon.rgba", stored)?;
    writer.write_all(ICON_RGBA_MAGIC)?;
    writer.write_all(&icon_to_write.width.to_le_bytes())?;
    writer.write_all(&icon_to_write.height.to_le_bytes())?;
    writer.write_all(&icon_to_write.rgba)?;

    let cursor = writer.finish()?;
    Ok(cursor.into_inner())
}

/// Дописывает ZIP-оверлей в конец исполняемого файла:
/// `exe || zip || zip_len(u64 LE) || magic`.
pub fn append_overlay(executable: &[u8], overlay_zip: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(executable.len() + overlay_zip.len() + OVERLAY_TRAILER_LEN);
    out.extend_from_slice(executable);
    out.extend_from_slice(overlay_zip);
    out.extend_from_slice(&(overlay_zip.len() as u64).to_le_bytes());
    out.extend_from_slice(OVERLAY_MAGIC);
    out
}

/// Читает ZIP-оверлей из конца файла (для отладки и тестов).
pub fn read_overlay_from_file(path: &Path) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < OVERLAY_TRAILER_LEN as u64 {
        return None;
    }
    file.seek(SeekFrom::Start(len - OVERLAY_TRAILER_LEN as u64)).ok()?;
    let mut trailer = [0u8; OVERLAY_TRAILER_LEN];
    file.read_exact(&mut trailer).ok()?;
    if &trailer[8..] != OVERLAY_MAGIC {
        return None;
    }
    let zip_len = u64::from_le_bytes(trailer[..8].try_into().ok()?);
    if zip_len == 0 || zip_len > len - OVERLAY_TRAILER_LEN as u64 {
        return None;
    }
    file.seek(SeekFrom::Start(len - OVERLAY_TRAILER_LEN as u64 - zip_len))
        .ok()?;
    let mut zip = vec![0u8; zip_len as usize];
    file.read_exact(&mut zip).ok()?;
    Some(zip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_roundtrip_layout() {
        let mut files = BTreeMap::new();
        files.insert("index.html".to_string(), b"<h1>x</h1>".to_vec());
        files.insert("assets/a.png".to_string(), vec![1u8, 2, 3, 4]);
        let icon = IconRgba::from_png_bytes(crate::icon::DEFAULT_ICON_PNG).unwrap();
        let zip = build_overlay_zip("{\"app_name\":\"X\"}", &files, &icon).unwrap();

        let mut archive = zip::ZipArchive::new(Cursor::new(zip.clone())).unwrap();
        let mut names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        names.sort();
        assert!(names.contains(&"app_config.json".to_string()));
        assert!(names.contains(&"icon.rgba".to_string()));
        assert!(names.contains(&"www/index.html".to_string()));
        assert!(names.contains(&"www/assets/a.png".to_string()));

        let exe = append_overlay(b"EXE", &zip);
        assert_eq!(&exe[exe.len() - 18..], OVERLAY_MAGIC);
        let zip_len = u64::from_le_bytes(
            exe[exe.len() - 26..exe.len() - 18].try_into().unwrap(),
        );
        assert_eq!(zip_len as usize, zip.len());
    }
}
