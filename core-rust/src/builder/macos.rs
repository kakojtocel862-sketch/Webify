//! Сборка macOS-приложения: `<slug>.app` с `Info.plist`, `icon.icns` и
//! исполняемым файлом (раннер + ZIP-оверлей) в `Contents/MacOS/`.

use std::fs;
use std::path::Path;

use crate::config::xml_escape;
use crate::error::{Result, WebifyError};
use crate::icon::IconRgba;
use crate::overlay::append_overlay;
use crate::templates;
use crate::types::Platform;

use super::linux::set_executable;
use super::{artifact_name, BuildContext};

/// Чанки `.icns` (все — PNG-данные, как в `scripts/gen_icons.py`).
const ICNS_CHUNKS: &[(&[u8; 4], u32)] = &[
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
];

pub(crate) fn build(ctx: &BuildContext<'_>, overlay_zip: &[u8]) -> Result<()> {
    let runner = templates::runner_macos()?;
    let app_dir = ctx
        .output_dir
        .join(artifact_name(Platform::MacOs, ctx.slug));

    // Пересборка поверх старого бандла: убираем устаревшие файлы.
    if app_dir.exists() {
        fs::remove_dir_all(&app_dir).map_err(|err| {
            WebifyError::Io(format!(
                "Не удалось очистить старую сборку «{}»: {err}",
                app_dir.display()
            ))
        })?;
    }

    let contents = app_dir.join("Contents");
    let macos_dir = contents.join("MacOS");
    let resources_dir = contents.join("Resources");
    write_dir(&macos_dir)?;
    write_dir(&resources_dir)?;

    let executable = append_overlay(runner, overlay_zip);
    let exe_path = macos_dir.join(ctx.slug);
    write_file(&exe_path, &executable)?;
    set_executable(&exe_path)?;

    let icns = build_icns(ctx.icon)?;
    write_file(&resources_dir.join("icon.icns"), &icns)?;
    write_file(&contents.join("PkgInfo"), b"APPL????")?;

    let plist = build_info_plist(ctx);
    write_file(&contents.join("Info.plist"), plist.as_bytes())?;
    Ok(())
}

fn build_info_plist(ctx: &BuildContext<'_>) -> String {
    let app_name = xml_escape(&ctx.config.app_name);
    let executable = xml_escape(ctx.slug);
    let bundle_id = xml_escape(&ctx.config.package_id);
    let version_name = xml_escape(&ctx.config.version_name);
    let version_code = ctx.config.version_code;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>{app_name}</string>
    <key>CFBundleExecutable</key>
    <string>{executable}</string>
    <key>CFBundleIconFile</key>
    <string>icon.icns</string>
    <key>CFBundleIdentifier</key>
    <string>{bundle_id}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{app_name}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>{version_name}</string>
    <key>CFBundleVersion</key>
    <string>{version_code}</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.15</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSAppTransportSecurity</key>
    <dict>
        <key>NSAllowsArbitraryLoads</key>
        <true/>
    </dict>
    <key>NSCameraUsageDescription</key>
    <string>Приложению нужен доступ к камере для работы сайта.</string>
    <key>NSMicrophoneUsageDescription</key>
    <string>Приложению нужен доступ к микрофону для работы сайта.</string>
    <key>NSLocationWhenInUseUsageDescription</key>
    <string>Приложению нужен доступ к геопозиции для работы сайта.</string>
</dict>
</plist>
"#
    )
}

/// Собирает `.icns` (заголовок `icns` + PNG-чанки `icp4…ic14`).
pub(crate) fn build_icns(icon: &IconRgba) -> Result<Vec<u8>> {
    let mut chunks: Vec<u8> = Vec::new();
    for (tag, size) in ICNS_CHUNKS {
        let png = icon.resized(*size).to_png()?;
        let chunk_len = u32::try_from(8 + png.len())
            .map_err(|_| WebifyError::build("Иконка ICNS слишком большая"))?;
        chunks.extend_from_slice(*tag);
        chunks.extend_from_slice(&chunk_len.to_be_bytes());
        chunks.extend_from_slice(&png);
    }
    let total = u32::try_from(8 + chunks.len())
        .map_err(|_| WebifyError::build("Иконка ICNS слишком большая"))?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(&chunks);
    Ok(out)
}

fn write_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось создать папку «{}»: {err}",
            path.display()
        ))
    })
}

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    fs::write(path, data).map_err(|err| {
        WebifyError::Io(format!(
            "Не удалось записать «{}»: {err}",
            path.display()
        ))
    })
}
