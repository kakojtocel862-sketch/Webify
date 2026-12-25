//! Сборка Android APK из встроенного `base_template.apk`.
//!
//! Шаблон один раз собирается Gradle'ом в CI (Kotlin-раннер, ресурсы,
//! демо-страница). Здесь мы:
//!   1. перепаковываем ZIP: подменяем `AndroidManifest.xml`
//!      (package, versionCode, versionName), `resources.arsc` (имя
//!      приложения и пакет), PNG-иконки по путям из шаблона;
//!   2. выкидываем старые `assets/www`, `assets/app_config.json`, `META-INF`;
//!   3. кладём новые исходники в `assets/www/` и `assets/app_config.json`;
//!   4. подписываем результат схемой APK Signature Scheme v2.

use std::fs;
use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::arsc::patch_resources_arsc;
use crate::axml::{patch_manifest, ManifestPatch};
use crate::error::{Result, WebifyError};
use crate::icon::{android_icon_kind_from_name, android_icon_png, density_from_apk_path};
use crate::signing::{load_or_create_identity, sign_apk_v2};
use crate::templates;
use crate::types::Platform;

use super::{artifact_name, BuildContext};

pub(crate) fn build(ctx: &BuildContext<'_>) -> Result<()> {
    let template = templates::base_template_apk()?;
    let mut archive = ZipArchive::new(Cursor::new(template)).map_err(|err| {
        WebifyError::template(format!(
            "base_template.apk не является ZIP-архивом: {err}"
        ))
    })?;

    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o644);
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut saw_manifest = false;
    let mut saw_arsc = false;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|err| {
            WebifyError::template(format!("Повреждённая запись base_template.apk: {err}"))
        })?;
        let name = entry.name().replace('\\', "/");

        if name.starts_with("META-INF/")
            || name == "assets/app_config.json"
            || name == "assets/www"
            || name.starts_with("assets/www/")
        {
            continue;
        }

        let mut data = Vec::with_capacity(entry.size().min(16 * 1024 * 1024) as usize);
        entry.read_to_end(&mut data).map_err(|err| {
            WebifyError::template(format!(
                "Не удалось прочитать «{name}» из base_template.apk: {err}"
            ))
        })?;

        if name == "AndroidManifest.xml" {
            saw_manifest = true;
            data = patch_manifest(
                &data,
                &ManifestPatch {
                    package_id: &ctx.config.package_id,
                    version_name: &ctx.config.version_name,
                    version_code: ctx.config.version_code,
                },
            )?;
        } else if name == "resources.arsc" {
            saw_arsc = true;
            data = patch_resources_arsc(&data, &ctx.config.package_id, &ctx.config.app_name)?;
        } else if name.starts_with("res/") {
            let file_name = name.rsplit('/').next().unwrap_or("");
            if let (Some(kind), Some(density)) = (
                android_icon_kind_from_name(file_name),
                density_from_apk_path(&name),
            ) {
                if let Some(png) = android_icon_png(ctx.icon, kind, &density) {
                    data = png;
                }
            }
        }

        // resources.arsc обязан лежать без сжатия и с выравниванием 4 байта
        // (Android 11+), нативные библиотеки — без сжатия и по странице.
        let options = if name == "resources.arsc" {
            stored.with_alignment(4)
        } else if name.ends_with(".so") {
            stored.with_alignment(4096)
        } else {
            deflated
        };

        writer.start_file(name.as_str(), options).map_err(zip_error)?;
        writer.write_all(&data).map_err(io_error)?;
    }

    if !saw_manifest || !saw_arsc {
        return Err(WebifyError::template(
            "В base_template.apk нет AndroidManifest.xml или resources.arsc — шаблон собран неверно",
        ));
    }

    writer
        .start_file("assets/app_config.json", deflated)
        .map_err(zip_error)?;
    writer
        .write_all(ctx.config_json.as_bytes())
        .map_err(io_error)?;

    for (rel, data) in &ctx.source.files {
        writer
            .start_file(format!("assets/www/{rel}").as_str(), deflated)
            .map_err(zip_error)?;
        writer.write_all(data).map_err(io_error)?;
    }

    let cursor = writer.finish().map_err(zip_error)?;
    let unsigned_apk = cursor.into_inner();

    let identity = load_or_create_identity(
        ctx.output_dir,
        &ctx.config.package_id,
        &ctx.config.app_name,
    )?;
    let signed_apk = sign_apk_v2(&unsigned_apk, &identity)?;

    let path = ctx
        .output_dir
        .join(artifact_name(Platform::Android, ctx.slug));
    fs::write(&path, &signed_apk).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })?;
    Ok(())
}

fn zip_error(err: zip::result::ZipError) -> WebifyError {
    WebifyError::build(format!("ZIP: {err}"))
}

fn io_error(err: std::io::Error) -> WebifyError {
    WebifyError::Io(err.to_string())
}
