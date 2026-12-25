//! Работа с иконкой приложения: загрузка пользовательской картинки,
//! масштабирование, PNG-кодирование и генерация Android-плотностей.

use std::io::Cursor;
use std::path::Path;

use image::{imageops, DynamicImage, ImageFormat, RgbaImage};

use crate::error::{Result, WebifyError};

/// Рабочий размер мастер-иконки (RGBA8).
pub const ICON_SIZE: u32 = 256;

/// Иконка по умолчанию (PNG, 256×256) — её подставляет build.rs.
pub const DEFAULT_ICON_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/templates/default-icon.png"));

/// Иконка в виде несжатых RGBA-пикселей (сверху вниз, без альфа-премультипликации).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl IconRgba {
    /// Декодирует PNG/JPEG/WebP/ICO/BMP/GIF и вписывает в квадрат `size`,
    /// сохраняя пропорции и центрируя на прозрачном фоне.
    pub fn from_dynamic(img: &DynamicImage, size: u32) -> Result<Self> {
        let size = size.max(16);
        let source = img.to_rgba8();
        let (w, h) = source.dimensions();
        if w == 0 || h == 0 {
            return Err(WebifyError::invalid("Иконка пустая (0×0)"));
        }
        let scale = (size as f32 / w as f32).min(size as f32 / h as f32);
        let nw = ((w as f32 * scale).round() as u32).clamp(1, size);
        let nh = ((h as f32 * scale).round() as u32).clamp(1, size);
        let resized = if nw == w && nh == h {
            source
        } else {
            imageops::resize(&source, nw, nh, imageops::FilterType::Lanczos3)
        };
        let mut canvas = RgbaImage::new(size, size);
        let ox = ((size - nw) / 2) as i64;
        let oy = ((size - nh) / 2) as i64;
        imageops::overlay(&mut canvas, &resized, ox, oy);
        Ok(Self {
            width: size,
            height: size,
            rgba: canvas.into_raw(),
        })
    }

    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self> {
        let img = image::load_from_memory(bytes)
            .map_err(|err| WebifyError::template(format!("Не удалось декодировать иконку: {err}")))?;
        Self::from_dynamic(&img, ICON_SIZE)
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let img = image::open(path).map_err(|err| {
            WebifyError::invalid(format!(
                "Не удалось открыть иконку «{}»: {err}",
                path.display()
            ))
        })?;
        Self::from_dynamic(&img, ICON_SIZE)
    }

    pub fn to_rgba_image(&self) -> RgbaImage {
        RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .unwrap_or_else(|| RgbaImage::new(self.width.max(1), self.height.max(1)))
    }

    /// Масштабирует иконку к квадрату `size×size`.
    pub fn resized(&self, size: u32) -> Self {
        let size = size.max(1);
        if size == self.width && size == self.height {
            return self.clone();
        }
        let source = self.to_rgba_image();
        let resized = imageops::resize(&source, size, size, imageops::FilterType::Lanczos3);
        Self {
            width: size,
            height: size,
            rgba: resized.into_raw(),
        }
    }

    /// PNG-байты иконки.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        let image = DynamicImage::ImageRgba8(self.to_rgba_image());
        let mut out = Vec::new();
        let mut cursor = Cursor::new(&mut out);
        image.write_to(&mut cursor, ImageFormat::Png)?;
        Ok(out)
    }

    /// Белая версия для монохромного слоя адаптивной иконки Android.
    pub fn white_silhouette(&self) -> Self {
        let mut rgba = self.rgba.clone();
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
            // Альфа сохраняется: themed-иконка окрашивается системой по маске.
        }
        Self {
            width: self.width,
            height: self.height,
            rgba,
        }
    }

    /// Круглая маска (для `ic_launcher_round`).
    pub fn with_circle_mask(&self) -> Self {
        let size = self.width.min(self.height);
        if size == 0 || self.width != self.height {
            return self.clone();
        }
        let mut img = self.to_rgba_image();
        let c = (size as f32 - 1.0) / 2.0;
        let r = size as f32 / 2.0;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - c;
                let dy = y as f32 - c;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > r {
                    img.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                } else if dist > r - 1.5 {
                    // Мягкий край ~1.5 px.
                    let t = ((r - dist) / 1.5).clamp(0.0, 1.0);
                    let mut px = *img.get_pixel(x, y);
                    px[3] = (px[3] as f32 * t).round() as u8;
                    img.put_pixel(x, y, px);
                }
            }
        }
        Self {
            width: size,
            height: size,
            rgba: img.into_raw(),
        }
    }
}

/// Загружает иконку пользователя или встроенную иконку Webify.
pub fn load_icon(path: Option<&str>) -> Result<IconRgba> {
    match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(raw) => {
            let path = Path::new(raw);
            if !path.is_file() {
                return Err(WebifyError::invalid(format!(
                    "Файл иконки не найден: {raw}"
                )));
            }
            IconRgba::from_file(path)
        }
        None => IconRgba::from_png_bytes(DEFAULT_ICON_PNG),
    }
}

// ---------------------------------------------------------------------------
// Android
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidIconKind {
    Legacy,
    Round,
    Foreground,
    Monochrome,
}

/// Множитель плотности Android (`mdpi` = 1.0 и т.д.).
pub fn density_scale(density: &str) -> Option<f32> {
    match density {
        "mdpi" => Some(1.0),
        "hdpi" => Some(1.5),
        "xhdpi" => Some(2.0),
        "xxhdpi" => Some(3.0),
        "xxxhdpi" => Some(4.0),
        _ => None,
    }
}

/// Генерирует PNG для конкретного типа иконки и плотности.
///
/// Размеры: legacy/round — 48dp, adaptive foreground/monochrome — 108dp,
/// при этом сам знак занимает 66dp по центру (безопасная зона adaptive-иконок).
pub fn android_icon_png(
    icon: &IconRgba,
    kind: AndroidIconKind,
    density: &str,
) -> Option<Vec<u8>> {
    let scale = density_scale(density)?;
    match kind {
        AndroidIconKind::Legacy => {
            let size = (48.0 * scale).round().max(1.0) as u32;
            icon.resized(size).to_png().ok()
        }
        AndroidIconKind::Round => {
            let size = (48.0 * scale).round().max(1.0) as u32;
            icon.resized(size).with_circle_mask().to_png().ok()
        }
        AndroidIconKind::Foreground => {
            let canvas = (108.0 * scale).round().max(1.0) as u32;
            let inner = (66.0 * scale).round().max(1.0) as u32;
            let composited = center_on_canvas(&icon.resized(inner), canvas);
            composited.to_png().ok()
        }
        AndroidIconKind::Monochrome => {
            let canvas = (108.0 * scale).round().max(1.0) as u32;
            let inner = (66.0 * scale).round().max(1.0) as u32;
            let composited = center_on_canvas(&icon.white_silhouette().resized(inner), canvas);
            composited.to_png().ok()
        }
    }
}

fn center_on_canvas(inner: &IconRgba, canvas_size: u32) -> IconRgba {
    let mut canvas = RgbaImage::new(canvas_size, canvas_size);
    let inner_img = inner.to_rgba_image();
    let ox = (canvas_size as i64 - inner.width as i64) / 2;
    let oy = (canvas_size as i64 - inner.height as i64) / 2;
    imageops::overlay(&mut canvas, &inner_img, ox, oy);
    IconRgba {
        width: canvas_size,
        height: canvas_size,
        rgba: canvas.into_raw(),
    }
}

/// Разбирает имя файла шаблона вида `ic_launcher_foreground.png`.
pub fn android_icon_kind_from_name(file_name: &str) -> Option<AndroidIconKind> {
    match file_name.to_ascii_lowercase().as_str() {
        "ic_launcher.png" => Some(AndroidIconKind::Legacy),
        "ic_launcher_round.png" => Some(AndroidIconKind::Round),
        "ic_launcher_foreground.png" => Some(AndroidIconKind::Foreground),
        "ic_launcher_monochrome.png" => Some(AndroidIconKind::Monochrome),
        _ => None,
    }
}

/// Достаёт имя плотности из пути ресурса APK:
/// `res/mipmap-xxhdpi-v4/ic_launcher.png` → `xxhdpi`.
pub fn density_from_apk_path(path: &str) -> Option<String> {
    let dir = path.rsplit('/').nth(1)?;
    let rest = dir.strip_prefix("mipmap-").or_else(|| dir.strip_prefix("drawable-"))?;
    let density = rest.split('-').next().unwrap_or(rest);
    if density_scale(density).is_some() {
        Some(density.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_icon_decodes() {
        let icon = IconRgba::from_png_bytes(DEFAULT_ICON_PNG).unwrap();
        assert_eq!(icon.width, ICON_SIZE);
        assert_eq!(icon.height, ICON_SIZE);
        assert_eq!(icon.rgba.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
    }

    #[test]
    fn paths_and_densities() {
        assert_eq!(density_scale("xxhdpi"), Some(3.0));
        assert_eq!(
            density_from_apk_path("res/mipmap-hdpi-v4/ic_launcher.png").as_deref(),
            Some("hdpi")
        );
        assert_eq!(
            android_icon_kind_from_name("ic_launcher_round.png"),
            Some(AndroidIconKind::Round)
        );
        let icon = IconRgba::from_png_bytes(DEFAULT_ICON_PNG).unwrap();
        for kind in [
            AndroidIconKind::Legacy,
            AndroidIconKind::Round,
            AndroidIconKind::Foreground,
            AndroidIconKind::Monochrome,
        ] {
            let png = android_icon_png(&icon, kind, "xxxhdpi").unwrap();
            assert_eq!(&png[..4], b"\x89PNG");
        }
    }
}
