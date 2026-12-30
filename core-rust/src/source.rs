//! Извлечение исходников приложения: URL, одиночный HTML, обычный
//! статический ZIP/папка или исходный проект Google AI Studio / Vite.
//!
//! Обычный ZIP и папка содержат только готовый статический сайт и не требуют
//! Node.js. Исходные проекты Google AI Studio без готового `dist/` собираются
//! через Node.js и npm; встроенный Rust/Babel-бандлер больше не используется.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::config::{html_escape, normalize_url, sanitize_entry};
use crate::error::{Result, WebifyError};
use crate::types::{BuildMode, SourceKind};

/// Максимум файлов в проекте.
pub const MAX_FILES: usize = 20_000;
/// Максимум на один файл (256 МБ).
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// Максимум на весь проект (1 ГБ).
pub const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
/// Максимум для HTML-строки, переданной прямо в `source`.
pub const MAX_INLINE_HTML_BYTES: usize = 32 * 1024 * 1024;

/// Результат извлечения исходников.
#[derive(Debug, Clone)]
pub struct ExtractedSource {
    pub kind: SourceKind,
    /// `local` — файлы лежат в `files`; `url` — открывать `start_url`.
    pub launch_mode: String,
    pub start_url: String,
    /// Точка входа относительно корня `files` (обычно `index.html`).
    pub entry: String,
    pub files: BTreeMap<String, Vec<u8>>,
    pub warnings: Vec<String>,
}

impl ExtractedSource {
    /// Текст предупреждений одной строкой (для логов/CLI).
    pub fn warnings_text(&self) -> String {
        if self.warnings.is_empty() {
            "—".to_string()
        } else {
            self.warnings.join("; ")
        }
    }
}

/// Главная точка входа `SourceExtractor`.
pub fn extract(kind: SourceKind, source: &str) -> Result<ExtractedSource> {
    extract_with_options(kind, source, BuildMode::default(), "")
}

/// Извлекает исходники. `build_mode` оставлен для обратной совместимости:
/// обычные ZIP/папки всегда статические, а `GoogleAiStudio` собирается
/// только через Node.js/npm (без тихого fallback на Rust/Babel).
pub fn extract_with_options(
    kind: SourceKind,
    source: &str,
    _build_mode: BuildMode,
    cache_dir: &str,
) -> Result<ExtractedSource> {
    match kind {
        SourceKind::Url => extract_url(source),
        SourceKind::Html => extract_html(source),
        SourceKind::Zip => extract_zip_static(Path::new(source.trim())),
        SourceKind::Folder => extract_folder_static(Path::new(source.trim())),
        SourceKind::GoogleAiStudio => {
            extract_google_ai_studio(Path::new(source.trim()), cache_dir)
        }
    }
}

// ---------------------------------------------------------------------------
// URL
// ---------------------------------------------------------------------------

fn extract_url(raw: &str) -> Result<ExtractedSource> {
    let url = normalize_url(raw).ok_or_else(|| {
        WebifyError::invalid(
            "Некорректная ссылка. Укажите адрес сайта, например https://example.com",
        )
    })?;

    let mut files = BTreeMap::new();
    files.insert(
        "index.html".to_string(),
        offline_fallback_page(&url).into_bytes(),
    );

    Ok(ExtractedSource {
        kind: SourceKind::Url,
        launch_mode: "url".to_string(),
        start_url: url,
        entry: "index.html".to_string(),
        files,
        warnings: Vec::new(),
    })
}

/// Локальная страница-заглушка для режима URL: показывается, если сайт
/// не загрузился (нет сети, сервер недоступен). Оформлена в Material 3
/// Expressive: тональная карточка ошибки, один герой (битая связь),
/// крупная кнопка «Повторить» и адрес сайта.
///
/// Вёрстка без внешних ресурсов и без JavaScript — ссылка «Повторить»
/// работает даже при отключённых скриптах.
pub fn offline_fallback_page(url: &str) -> String {
    let safe_href = html_escape(url);
    OFFLINE_PAGE.replace("{{URL_HREF}}", &safe_href)
}

const OFFLINE_PAGE: &str = r##"<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
<meta name="theme-color" content="#006A60" />
<title>Сайт не открылся — Webify</title>
<style>
  /* Токены Material 3 Expressive для Webify (seed #006A60). */
  :root {
    color-scheme: light dark;
    --surface: #F4FBF7;
    --surface-container-lowest: #FFFFFF;
    --surface-container-high: #D3EAE3;
    --surface-container-highest: #C7E3DB;
    --on-surface: #0F2A26;
    --on-surface-variant: #4B6B65;
    --primary: #006A60;
    --on-primary: #FFFFFF;
    --primary-container: #B4F0E5;
    --on-primary-container: #00201C;
    --secondary-container: #CDE8E1;
    --on-secondary-container: #06201B;
    --error: #A8362A;
    --on-error: #FFFFFF;
    --error-container: #FFDAD4;
    --on-error-container: #3D0600;
    --focus: var(--primary);

    --space-1: 4px;
    --space-2: 8px;
    --space-3: 12px;
    --space-4: 16px;
    --space-6: 24px;
    --space-8: 32px;
    --space-12: 48px;
    --shape-sm: 8px;
    --shape-md: 12px;
    --shape-lg: 16px;
    --shape-xl: 28px;
    --shape-xl-increased: 32px;
    --shape-full: 999px;

    --font-sans: "Google Sans Flex", "Google Sans", Roboto, system-ui, -apple-system, "Segoe UI", sans-serif;
    --font-display: Fraunces, "Iowan Old Style", "Noto Serif", Georgia, serif;
    --font-mono: "Google Sans Code", ui-monospace, "SFMono-Regular", Menlo, Consolas, monospace;

    --motion-spatial-fast: 360ms cubic-bezier(0.34, 1.56, 0.64, 1);
    --motion-effects-fast: 150ms cubic-bezier(0.2, 0, 0, 1);
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --surface: #0B1F1B;
      --surface-container-lowest: #06120F;
      --surface-container-high: #1D3A34;
      --surface-container-highest: #264740;
      --on-surface: #D4EBE4;
      --on-surface-variant: #A6C4BC;
      --primary: #7BE2D2;
      --on-primary: #003730;
      --primary-container: #005048;
      --on-primary-container: #B4F0E5;
      --secondary-container: #2E4A44;
      --on-secondary-container: #CDE8E1;
      --error: #FFB4AB;
      --on-error: #690005;
      --error-container: #7E1B12;
      --on-error-container: #FFDAD4;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    :root {
      --motion-spatial-fast: 0ms linear;
      --motion-effects-fast: 0ms linear;
    }
  }

  *, *::before, *::after { box-sizing: border-box; }
  html { -webkit-text-size-adjust: 100%; }
  body {
    margin: 0;
    background: var(--surface);
    color: var(--on-surface);
    font-family: var(--font-sans);
    -webkit-font-smoothing: antialiased;
  }
  .screen {
    width: 100%;
    max-width: 480px;
    min-height: 100vh;
    min-height: 100dvh;
    margin: 0 auto;
    padding: calc(var(--space-8) + env(safe-area-inset-top, 0px)) var(--space-4)
             calc(var(--space-12) + env(safe-area-inset-bottom, 0px));
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-6);
  }

  .eyebrow {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 16px;
    font-weight: 500;
    letter-spacing: 1.2px;
    text-transform: uppercase;
    color: var(--on-surface-variant);
  }
  .display {
    margin: 0;
    font-family: var(--font-display);
    font-size: 36px;
    line-height: 44px;
    font-weight: 600;
    letter-spacing: -0.25px;
    text-wrap: balance;
  }
  .display em { font-style: italic; color: var(--primary); }
  .body-medium { margin: 0; font-size: 14px; line-height: 20px; font-weight: 400; letter-spacing: 0.25px; color: var(--on-surface-variant); }
  .body-small { margin: 0; font-size: 12px; line-height: 16px; font-weight: 400; letter-spacing: 0.4px; color: var(--on-surface-variant); }
  .data-small {
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 14px;
    font-weight: 500;
    letter-spacing: 0.3px;
  }

  .brand-row { display: flex; align-items: center; gap: var(--space-3); }
  .brand {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: var(--shape-md);
    overflow: hidden;
    display: grid;
    place-items: center;
  }
  .brand svg { width: 100%; height: 100%; display: block; }

  /* Карточка ошибки: тональный error-container, без теней и разделителей. */
  .offline-card {
    border-radius: var(--shape-xl-increased);
    background: var(--error-container);
    color: var(--on-error-container);
    padding: var(--space-6);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .offline-card .eyebrow { color: var(--on-error-container); opacity: 0.8; }
  .hero-seat { width: 72px; height: 72px; display: grid; place-items: center; margin-bottom: var(--space-1); }
  .hero-seat svg { width: 100%; height: 100%; display: block; }
  .offline-card .body-medium { color: var(--on-error-container); opacity: 0.9; }
  .url {
    display: block;
    margin: var(--space-1) 0 0;
    padding: var(--space-3) var(--space-4);
    border-radius: var(--shape-lg);
    background: var(--surface-container-lowest);
    color: var(--on-surface);
    text-align: left;
    overflow-wrap: anywhere;
    word-break: break-all;
  }

  .btn {
    width: 100%;
    min-height: 56px;
    padding: 0 var(--space-6);
    margin-top: var(--space-2);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    border-radius: var(--shape-full);
    background: var(--primary);
    color: var(--on-primary);
    font-family: var(--font-sans);
    font-size: 15px;
    line-height: 20px;
    font-weight: 700;
    letter-spacing: 0.1px;
    text-decoration: none;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    transition: border-radius var(--motion-spatial-fast), transform var(--motion-spatial-fast);
  }
  .btn:active { border-radius: var(--shape-lg); transform: scale(0.97); }
  .btn:focus-visible { outline: 3px solid var(--focus); outline-offset: 3px; }
  .btn svg { width: 20px; height: 20px; flex: none; }
</style>
</head>
<body>
  <main class="screen">
    <div class="brand-row">
      <span class="brand" aria-hidden="true">
        <svg viewBox="0 0 512 512">
          <defs>
            <linearGradient id="wf-bg" x1="46" y1="20" x2="466" y2="492" gradientUnits="userSpaceOnUse">
              <stop offset="0" stop-color="#00382F" />
              <stop offset="0.48" stop-color="#006A60" />
              <stop offset="1" stop-color="#26A69A" />
            </linearGradient>
          </defs>
          <rect width="512" height="512" rx="128" fill="url(#wf-bg)" />
          <g fill="none" stroke="#FFFFFF" stroke-width="58" stroke-linecap="round" stroke-linejoin="round">
            <path d="M 106 166 L 181 341 L 258 244" />
            <path d="M 254 244 L 331 341 L 406 166" />
          </g>
          <path d="M 406 70 C 409.5 93 416 99.5 439 103 C 416 106.5 409.5 113 406 136 C 402.5 113 396 106.5 373 103 C 396 99.5 402.5 93 406 70 Z" fill="#E8F5A2" />
        </svg>
      </span>
      <p class="eyebrow">Webify · режим ссылки</p>
    </div>

    <section class="offline-card" aria-labelledby="offline-title">
      <span class="hero-seat" aria-hidden="true">
        <svg viewBox="0 0 100 100">
          <path d="M50 6 L59.3 15.2 L72 11.9 L75.5 24.5 L88.1 28 L84.8 40.7 L94 50 L84.8 59.3 L88.1 72 L75.5 75.5 L72 88.1 L59.3 84.8 L50 94 L40.7 84.8 L28 88.1 L24.5 75.5 L11.9 72 L15.2 59.3 L6 50 L15.2 40.7 L11.9 28 L24.5 24.5 L28 11.9 L40.7 15.2 Z"
                style="fill: var(--surface-container-lowest); stroke: var(--surface-container-lowest)" stroke-width="7" stroke-linejoin="round" />
          <g transform="translate(29 29) scale(1.75)" fill="none" style="stroke: var(--error)" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 3l18 18" />
            <path d="M8.6 6.3A5.5 5.5 0 0 1 18.7 10a4 4 0 0 1 1.4 7.4" />
            <path d="M16.5 17.5H7a4.2 4.2 0 0 1-2.4-7.6" />
          </g>
        </svg>
      </span>
      <p class="eyebrow">Сайт не открылся</p>
      <h1 id="offline-title" class="display">Нет <em>связи</em> с сайтом.</h1>
      <p class="body-medium">Проверьте подключение к интернету и попробуйте ещё раз — приложение загрузит страницу заново.</p>
      <span class="url data-small">{{URL_HREF}}</span>
      <a class="btn" id="retry" href="{{URL_HREF}}" rel="noopener">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M5 12.5a7 7 0 0 1 11.9-5" />
          <path d="M19 3.5v4.5h-4.5" />
          <path d="M19 11.5a7 7 0 0 1-11.9 5" />
          <path d="M5 20.5V16h4.5" />
        </svg>
        Повторить
      </a>
    </section>

    <p class="body-small">Если сайт открывается в браузере, но не здесь — возможно, он запрещает встраивание.</p>
  </main>
</body>
</html>
"##;

// ---------------------------------------------------------------------------
// Одиночный HTML
// ---------------------------------------------------------------------------

fn extract_html(source: &str) -> Result<ExtractedSource> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(WebifyError::invalid(
            "HTML-исходник пуст: передайте путь к .html файлу или саму разметку",
        ));
    }

    let bytes: Vec<u8> = if trimmed.starts_with('<') {
        if trimmed.len() > MAX_INLINE_HTML_BYTES {
            return Err(WebifyError::invalid(format!(
                "HTML слишком большой ({} МБ > {} МБ)",
                trimmed.len() / 1024 / 1024,
                MAX_INLINE_HTML_BYTES / 1024 / 1024
            )));
        }
        trimmed.as_bytes().to_vec()
    } else {
        let path = Path::new(trimmed);
        let meta = std::fs::metadata(path).map_err(|err| {
            WebifyError::source(format!(
                "Не удалось открыть HTML-файл «{}»: {err}",
                path.display()
            ))
        })?;
        if !meta.is_file() {
            return Err(WebifyError::source(format!(
                "«{}» — не файл. Для папки выберите тип исходника «folder»",
                path.display()
            )));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(WebifyError::source(format!(
                "HTML-файл больше {} МБ",
                MAX_FILE_BYTES / 1024 / 1024
            )));
        }
        std::fs::read(path).map_err(|err| {
            WebifyError::source(format!("Не удалось прочитать «{}»: {err}", path.display()))
        })?
    };

    if bytes.is_empty() {
        return Err(WebifyError::source("HTML-файл пустой"));
    }

    let mut files = BTreeMap::new();
    files.insert("index.html".to_string(), bytes);

    Ok(ExtractedSource {
        kind: SourceKind::Html,
        launch_mode: "local".to_string(),
        start_url: String::new(),
        entry: "index.html".to_string(),
        files,
        warnings: Vec::new(),
    })
}

// ---------------------------------------------------------------------------
// ZIP
// ---------------------------------------------------------------------------

fn read_zip(path: &Path) -> Result<(BTreeMap<String, Vec<u8>>, Vec<String>)> {
    let file = File::open(path).map_err(|err| {
        WebifyError::source(format!(
            "Не удалось открыть ZIP-архив «{}»: {err}",
            path.display()
        ))
    })?;
    let meta = file
        .metadata()
        .map_err(|err| WebifyError::source(format!("Не удалось прочитать размер архива: {err}")))?;
    if !meta.is_file() {
        return Err(WebifyError::source(format!(
            "«{}» не является файлом ZIP-архива",
            path.display()
        )));
    }

    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        WebifyError::source(format!(
            "Не удалось открыть «{}» как ZIP-архив: {err}",
            path.display()
        ))
    })?;

    let mut raw_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut total: u64 = 0;

    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(e) => e,
            Err(err) => {
                warnings.push(format!("Повреждённая запись архива #{index} пропущена: {err}"));
                continue;
            }
        };
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.ends_with('/') || entry.is_dir() {
            continue;
        }
        let Some(name) = sanitize_archive_path(&raw_name) else {
            warnings.push(format!("Подозрительный путь в архиве пропущен: {raw_name}"));
            continue;
        };
        if should_skip_path(&name) {
            continue;
        }
        if raw_files.len() >= MAX_FILES {
            return Err(WebifyError::source(format!(
                "В архиве больше {MAX_FILES} файлов — это не похоже на веб-приложение"
            )));
        }
        if entry.size() > MAX_FILE_BYTES {
            warnings.push(format!(
                "Файл «{name}» больше {} МБ и пропущен",
                MAX_FILE_BYTES / 1024 / 1024
            ));
            continue;
        }

        let mut buf: Vec<u8> = Vec::with_capacity(entry.size().min(8 * 1024 * 1024) as usize);
        if let Err(err) = (&mut entry)
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut buf)
        {
            warnings.push(format!("Не удалось распаковать «{name}»: {err}"));
            continue;
        }
        if buf.len() as u64 > MAX_FILE_BYTES {
            warnings.push(format!(
                "Файл «{name}» после распаковки больше {} МБ и пропущен",
                MAX_FILE_BYTES / 1024 / 1024
            ));
            continue;
        }
        total = total.saturating_add(buf.len() as u64);
        if total > MAX_TOTAL_BYTES {
            return Err(WebifyError::source(
                "Содержимое архива слишком большое (больше 1 ГБ)",
            ));
        }
        raw_files.insert(name, buf);
    }

    if raw_files.is_empty() {
        return Err(WebifyError::source("ZIP-архив пуст или содержит только служебные файлы"));
    }
    Ok((raw_files, warnings))
}

fn extract_zip_static(path: &Path) -> Result<ExtractedSource> {
    let (files, warnings) = read_zip(path)?;
    finish_static(SourceKind::Zip, files, warnings, "архиве")
}

/// Нормализует путь из ZIP и защищает от zip-slip (`../`, абсолютные пути,
/// диски `C:`). Возвращает `None`, если путь небезопасен.
fn sanitize_archive_path(raw: &str) -> Option<String> {
    if raw.starts_with('/') || raw.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains(':') {
            return None;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

// ---------------------------------------------------------------------------
// Папка
// ---------------------------------------------------------------------------

fn read_folder(root: &Path) -> Result<(BTreeMap<String, Vec<u8>>, Vec<String>)> {
    let meta = std::fs::metadata(root).map_err(|err| {
        WebifyError::source(format!(
            "Не удалось открыть папку «{}»: {err}",
            root.display()
        ))
    })?;
    if !meta.is_dir() {
        return Err(WebifyError::source(format!(
            "«{}» — не папка. Для файла выберите тип исходника «html» или «zip»",
            root.display()
        )));
    }

    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut total: u64 = 0;
    walk_folder(root, root, &mut files, &mut warnings, &mut total, 0)?;

    if files.is_empty() {
        return Err(WebifyError::source("В папке не найдено подходящих файлов"));
    }
    Ok((files, warnings))
}

fn extract_folder_static(root: &Path) -> Result<ExtractedSource> {
    let (files, warnings) = read_folder(root)?;
    finish_static(SourceKind::Folder, files, warnings, "папке")
}

fn extract_google_ai_studio(root: &Path, cache_dir: &str) -> Result<ExtractedSource> {
    let meta = std::fs::metadata(root).map_err(|err| {
        WebifyError::source(format!(
            "Не удалось открыть исходник Google AI Studio «{}»: {err}",
            root.display()
        ))
    })?;
    let (files, warnings, where_) = if meta.is_dir() {
        let (files, warnings) = read_folder(root)?;
        (files, warnings, "папке")
    } else {
        let (files, warnings) = read_zip(root)?;
        (files, warnings, "архиве")
    };
    finish_google_ai_studio(files, warnings, where_, cache_dir)
}

fn walk_folder(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
    warnings: &mut Vec<String>,
    total: &mut u64,
    depth: usize,
) -> Result<()> {
    if depth > 32 {
        warnings.push(format!(
            "Слишком глубокая вложенность папок, каталог пропущен: {}",
            dir.display()
        ));
        return Ok(());
    }
    let entries = std::fs::read_dir(dir).map_err(|err| {
        WebifyError::source(format!("Не удалось прочитать папку «{}»: {err}", dir.display()))
    })?;

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            // Симлинки пропускаем: они могут вести наружу или зацикливаться.
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            if is_skipped_dir(&name) {
                continue;
            }
            walk_folder(root, &path, files, warnings, total, depth + 1)?;
        } else if file_type.is_file() {
            if is_skipped_file(&name) {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let rel = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            if rel.is_empty() || should_skip_path(&rel) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.len() > MAX_FILE_BYTES {
                warnings.push(format!(
                    "Файл «{rel}» больше {} МБ и пропущен",
                    MAX_FILE_BYTES / 1024 / 1024
                ));
                continue;
            }
            if files.len() >= MAX_FILES {
                return Err(WebifyError::source(format!(
                    "В папке больше {MAX_FILES} файлов — это не похоже на веб-приложение"
                )));
            }
            *total = total.saturating_add(meta.len());
            if *total > MAX_TOTAL_BYTES {
                return Err(WebifyError::source(
                    "Содержимое папки слишком большое (больше 1 ГБ)",
                ));
            }
            let data = std::fs::read(&path).map_err(|err| {
                WebifyError::source(format!("Не удалось прочитать «{rel}»: {err}"))
            })?;
            files.insert(rel, data);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Общая логика: выбор корня проекта и точки входа
// ---------------------------------------------------------------------------

fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | ".git"
            | ".svn"
            | ".hg"
            | "__MACOSX"
            | ".idea"
            | ".vscode"
            | ".gradle"
            | ".cache"
            | "target"
    )
}

fn is_skipped_file(name: &str) -> bool {
    matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini" | "Desktop.ini")
        || name.starts_with("._")
}

fn should_skip_path(path: &str) -> bool {
    let mut segments: Vec<&str> = path.split('/').collect();
    let Some(file_name) = segments.pop() else {
        return true;
    };
    if segments.iter().any(|seg| is_skipped_dir(seg)) {
        return true;
    }
    is_skipped_file(file_name)
}

/// Выбирает корень проекта: ищет `index.html`/`index.htm` (или, если их нет,
/// любой html-файл), отдавая предпочтение минимальной глубине, а при равной
/// глубине — папке с наибольшим числом файлов. Возвращает файлы относительно
/// выбранного корня и путь точки входа.
fn select_root(
    files: BTreeMap<String, Vec<u8>>,
    warnings: &mut Vec<String>,
    where_: &str,
) -> Result<(BTreeMap<String, Vec<u8>>, String)> {
    let mut candidates: Vec<String> = files
        .keys()
        .filter(|p| {
            let lower = p.to_ascii_lowercase();
            lower.ends_with("/index.html") || lower == "index.html"
                || lower.ends_with("/index.htm") || lower == "index.htm"
        })
        .cloned()
        .collect();

    if candidates.is_empty() {
        candidates = files
            .keys()
            .filter(|p| {
                let lower = p.to_ascii_lowercase();
                lower.ends_with(".html") || lower.ends_with(".htm")
            })
            .cloned()
            .collect();
        if !candidates.is_empty() {
            warnings.push(
                "index.html не найден; точкой входа выбран первый подходящий HTML-файл"
                    .to_string(),
            );
        }
    }

    if candidates.is_empty() {
        return Err(WebifyError::source(format!(
            "В {where_} не найден index.html — соберите проект (например, npm run build) и повторите"
        )));
    }

    struct Candidate {
        path: String,
        prefix: String,
        depth: usize,
        file_count: usize,
    }

    let mut scored: Vec<Candidate> = candidates
        .into_iter()
        .map(|path| {
            let prefix = match path.rfind('/') {
                Some(idx) => path[..=idx].to_string(),
                None => String::new(),
            };
            let depth = prefix.matches('/').count();
            let file_count = files.keys().filter(|k| k.starts_with(&prefix)).count();
            Candidate {
                path,
                prefix,
                depth,
                file_count,
            }
        })
        .collect();

    scored.sort_by(|a, b| {
        a.depth
            .cmp(&b.depth)
            .then_with(|| b.file_count.cmp(&a.file_count))
            .then_with(|| a.path.cmp(&b.path))
    });
    let best = scored.remove(0);

    // Если index.html нашёлся глубоко, а рядом в корне есть файлы — сообщим.
    let root_prefix = best.prefix;
    let entry = best
        .path
        .strip_prefix(&root_prefix)
        .unwrap_or(&best.path)
        .to_string();

    let mut result: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut dropped = 0usize;
    for (path, data) in files {
        if let Some(rel) = path.strip_prefix(&root_prefix) {
            if rel.is_empty() {
                continue;
            }
            result.insert(rel.to_string(), data);
        } else {
            dropped += 1;
        }
    }

    if !root_prefix.is_empty() && dropped > 0 {
        warnings.push(format!(
            "Корень проекта определён как «{}»: файлы вне него ({dropped} шт.) проигнорированы",
            root_prefix.trim_end_matches('/')
        ));
    }

    let entry = sanitize_entry(&entry);
    if !result.contains_key(&entry) {
        return Err(WebifyError::source(format!(
            "Не удалось определить точку входа в {where_} (ожидался «{entry}»)"
        )));
    }
    Ok((result, entry))
}

/// Если в корне лежат исходники Vite/AI Studio, а рядом есть готовая
/// сборка `dist/`, `build/` или `out/`, берём её.
fn prefer_ready_build(
    mut files: BTreeMap<String, Vec<u8>>,
    mut entry: String,
    warnings: &mut Vec<String>,
) -> Result<(BTreeMap<String, Vec<u8>>, String)> {
    if !is_unbuilt_web_source(&files, &entry) {
        return Ok((files, entry));
    }
    let built_dir = ["dist", "build", "out"]
        .into_iter()
        .find(|dir| files.contains_key(&format!("{dir}/index.html")));
    if let Some(dir) = built_dir {
        let prefix = format!("{dir}/");
        let mut built = BTreeMap::new();
        for (path, data) in files {
            if let Some(rel) = path.strip_prefix(&prefix) {
                if !rel.is_empty() {
                    built.insert(rel.to_string(), data);
                }
            }
        }
        if built.contains_key("index.html") {
            warnings.push(format!(
                "Обнаружена готовая сборка в «{dir}/» — использована она вместо исходников"
            ));
            return Ok((built, "index.html".to_string()));
        }
        return Err(WebifyError::source(format!(
            "В «{dir}/index.html» не удалось найти готовую сборку"
        )));
    }
    Ok((files, entry))
}

/// Обычный ZIP / папка: только готовый статический сайт, без Node.js и npm.
fn finish_static(
    kind: SourceKind,
    files: BTreeMap<String, Vec<u8>>,
    mut warnings: Vec<String>,
    where_: &str,
) -> Result<ExtractedSource> {
    let (files, entry) = select_root(files, &mut warnings, where_)?;
    let (files, entry) = prefer_ready_build(files, entry, &mut warnings)?;

    if is_unbuilt_web_source(&files, &entry) {
        return Err(WebifyError::source(format!(
            "В {where_} находится исходный проект Vite / Google AI Studio (index.html ссылается \
             на /src/…, .ts или .tsx), а не готовый статический сайт. Обычный ZIP и папка \
             не запускают npm-сборку: выберите тип исходника «Google AI Studio», чтобы \
             собрать проект через Node.js и npm, либо соберите его вручную \
             (`npm install && npm run build`) и выберите готовую папку dist или её ZIP."
        )));
    }

    Ok(ExtractedSource {
        kind,
        launch_mode: "local".to_string(),
        start_url: String::new(),
        entry,
        files,
        warnings,
    })
}

/// Исходный проект Google AI Studio / Vite: готовая сборка используется как
/// есть, а иначе проект обязательно собирается через Node.js и npm. Тихий
/// fallback на встроенный Rust/Babel-бандлер отключён.
fn finish_google_ai_studio(
    files: BTreeMap<String, Vec<u8>>,
    mut warnings: Vec<String>,
    where_: &str,
    cache_dir: &str,
) -> Result<ExtractedSource> {
    let (files, entry) = select_root(files, &mut warnings, where_)?;
    let (mut result, mut entry) = prefer_ready_build(files, entry, &mut warnings)?;

    if is_unbuilt_web_source(&result, &entry) {
        let has_manifest = package_json(&result).is_some();
        let can_build = has_manifest && (package_has_build_script(&result) || package_uses_vite(&result));
        if !can_build {
            return Err(WebifyError::source(
                "В исходнике Google AI Studio нет package.json со скриптом сборки Vite. \
                 Соберите проект вручную (`npm install && npm run build`) и выберите \
                 готовую папку dist (ZIP или папку).".to_string(),
            ));
        }

        let built = build_google_ai_studio_project(&result, cache_dir)?;
        warnings.push(
            "Проект Google AI Studio собран через Node.js и npm (Vite)".to_string(),
        );
        result = built;
        entry = "index.html".to_string();
    }

    Ok(ExtractedSource {
        kind: SourceKind::GoogleAiStudio,
        launch_mode: "local".to_string(),
        start_url: String::new(),
        entry,
        files: result,
        warnings,
    })
}

// ---------------------------------------------------------------------------
// Исходные проекты Vite / Google AI Studio
// ---------------------------------------------------------------------------

/// Достаёт значения атрибута `name` из HTML-тега (без полноценного парсера,
/// но с учётом кавычек и границ имени атрибута).
fn html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let name_lower = name.to_ascii_lowercase();
    let nlen = name_lower.len();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find(&name_lower) {
        let idx = from + rel;
        let before_ok = idx == 0
            || matches!(bytes[idx - 1], b' ' | b'\t' | b'\n' | b'\r' | b'<');
        let after_idx = idx + nlen;
        let after_ok = after_idx < bytes.len()
            && !(bytes[after_idx].is_ascii_alphanumeric()
                || bytes[after_idx] == b'_'
                || bytes[after_idx] == b'-');
        from = idx + nlen;
        if !before_ok || !after_ok {
            continue;
        }
        let rest = tag[after_idx..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let inner = &rest[quote.len_utf8()..];
            let end = inner.find(quote).unwrap_or(inner.len());
            return Some(inner[..end].to_string());
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        return Some(rest[..end].to_string());
    }
    None
}

/// Список `src` у тегов `<script>` в HTML.
fn script_srcs(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find("<script") {
        let start = from + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let tag_end = start + end_rel;
        if let Some(src) = html_attr(&html[start..tag_end], "src") {
            out.push(src);
        }
        from = tag_end + 1;
    }
    out
}

fn package_json(files: &BTreeMap<String, Vec<u8>>) -> Option<serde_json::Value> {
    let raw = files.get("package.json")?;
    serde_json::from_slice::<serde_json::Value>(raw).ok()
}

fn package_uses_vite(files: &BTreeMap<String, Vec<u8>>) -> bool {
    if files
        .keys()
        .any(|p| p.starts_with("vite.config.") && !p.contains('/'))
    {
        return true;
    }
    let Some(pkg) = package_json(files) else {
        return false;
    };
    for section in ["dependencies", "devDependencies"] {
        if pkg
            .get(section)
            .and_then(|v| v.as_object())
            .map(|deps| deps.contains_key("vite"))
            .unwrap_or(false)
        {
            return true;
        }
    }
    let script_has_vite = |script: &str| script.contains("vite");
    ["build", "dev"]
        .iter()
        .filter_map(|key| pkg.get("scripts").and_then(|s| s.get(*key)).and_then(|v| v.as_str()))
        .any(script_has_vite)
}

fn package_has_build_script(files: &BTreeMap<String, Vec<u8>>) -> bool {
    package_json(files)
        .and_then(|pkg| {
            pkg.get("scripts")
                .and_then(|s| s.get("build"))
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
        })
        .unwrap_or(false)
}

/// Содержит ли HTML точку входа, которую браузер не сможет выполнить без
/// сборки: TS/JSX или Vite-путь `/src/...`.
fn is_unbuilt_web_source(files: &BTreeMap<String, Vec<u8>>, entry: &str) -> bool {
    let Some(html_bytes) = files.get(entry).or_else(|| files.get("index.html")) else {
        return false;
    };
    let html = String::from_utf8_lossy(html_bytes);
    let srcs = script_srcs(&html);
    let has_ts_source = srcs.iter().any(|src| {
        let clean = src
            .split(['?', '#'])
            .next()
            .unwrap_or(src)
            .to_ascii_lowercase();
        clean.ends_with(".ts")
            || clean.ends_with(".tsx")
            || clean.ends_with(".jsx")
    });
    if has_ts_source {
        return true;
    }
    let uses_src_dir = srcs.iter().any(|src| {
        let clean = src.trim().trim_start_matches("./");
        clean.starts_with("/src/") || clean.starts_with("src/")
    });
    let vite = package_uses_vite(files) || html.contains("/@vite/client");
    uses_src_dir && vite
}

fn command_output_excerpt(stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = String::new();
    let err = String::from_utf8_lossy(stderr);
    let out = String::from_utf8_lossy(stdout);
    if !err.trim().is_empty() {
        text.push_str(err.trim());
    }
    if !out.trim().is_empty() {
        if !text.is_empty() {
            text.push_str("; ");
        }
        text.push_str(out.trim());
    }
    let max = 1200;
    if text.chars().count() > max {
        let suffix: String = text
            .chars()
            .rev()
            .take(max)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        format!("…{}", suffix)
    } else {
        text
    }
}

fn resolve_npm() -> String {
    std::env::var("WEBIFY_NPM")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "npm.cmd".to_string()
            } else {
                "npm".to_string()
            }
        })
}

fn build_google_ai_studio_project(
    project: &BTreeMap<String, Vec<u8>>,
    cache_dir: &str,
) -> Result<BTreeMap<String, Vec<u8>>> {
    if let Some(runtime) = crate::node_runtime::mobile_runtime() {
        return build_vite_with_mobile_node(project, &runtime, cache_dir);
    }
    let npm = resolve_npm();
    build_vite_with_npm_program(project, &npm, cache_dir)
}

fn make_build_tmp_dir(cache_dir: &str) -> Result<std::path::PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = format!("webify-npm-build-{}-{nanos}", std::process::id());
    // На Android системная /tmp (или /data/local/tmp) недоступна приложению,
    // поэтому сначала пробуем папку кэша из BuildRequest.cache_dir.
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    let trimmed_cache = cache_dir.trim();
    if !trimmed_cache.is_empty() {
        candidates.push(Path::new(trimmed_cache).join("tmp").join(&name));
    }
    candidates.push(std::env::temp_dir().join(&name));
    let mut last_error = None;
    for tmp in candidates {
        match std::fs::create_dir_all(&tmp) {
            Ok(()) => return Ok(tmp),
            Err(err) => last_error = Some(err),
        }
    }
    let err = last_error
        .map(|e| e.to_string())
        .unwrap_or_else(|| "нет доступных каталогов".to_string());
    Err(WebifyError::source(format!(
        "Не удалось создать временную папку для сборки: {err}"
    )))
}

fn write_project_files(
    project: &BTreeMap<String, Vec<u8>>,
    tmp: &Path,
) -> Result<()> {
    for (rel, data) in project {
        if rel.is_empty() || rel.starts_with('/') || rel.split('/').any(|s| s == ".." || s == ".") {
            continue;
        }
        let target = tmp.join(rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                WebifyError::source(format!("Не удалось подготовить файлы проекта: {err}"))
            })?;
        }
        std::fs::write(&target, data).map_err(|err| {
            WebifyError::source(format!("Не удалось записать файл проекта «{rel}»: {err}"))
        })?;
    }
    Ok(())
}

fn collect_built_files(tmp: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
    for dir in ["dist", "build", "out"] {
        let out_dir = tmp.join(dir);
        if !out_dir.join("index.html").is_file() {
            continue;
        }
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut warnings = Vec::new();
        let mut total = 0u64;
        walk_folder(&out_dir, &out_dir, &mut files, &mut warnings, &mut total, 0)?;
        if files.contains_key("index.html") {
            return Ok(files);
        }
    }
    Err(WebifyError::source(
        "сборка завершилась, но не создала dist/index.html",
    ))
}

/// Собирает Vite/AI Studio проект через локальный npm и возвращает файлы
/// из `dist/` (или `build/`, `out/`) как готовую статическую площадку.
fn build_vite_with_npm_program(
    project: &BTreeMap<String, Vec<u8>>,
    npm: &str,
    cache_dir: &str,
) -> Result<BTreeMap<String, Vec<u8>>> {
    use std::process::Command;

    let tmp = make_build_tmp_dir(cache_dir)?;
    let result = (|| -> Result<BTreeMap<String, Vec<u8>>> {
        write_project_files(project, &tmp)?;

        let mut install_cmd = Command::new(npm);
        install_cmd
            .args(["install", "--no-audit", "--no-fund", "--loglevel=error"])
            .current_dir(&tmp);
        configure_npm_command(&mut install_cmd, npm);
        let install = install_cmd.output().map_err(|err| {
            WebifyError::source(format!(
                "Node.js / npm недоступны ({err}). Установите Node.js (на десктопе — \
                 в разделе «Среда Node.js») или соберите проект вручную \
                 (`npm install && npm run build`) и выберите готовую папку dist (ZIP)."
            ))
        })?;
        if !install.status.success() {
            return Err(WebifyError::source(format!(
                "npm install завершился с ошибкой: {}",
                command_output_excerpt(&install.stdout, &install.stderr)
            )));
        }

        let mut build_cmd = Command::new(npm);
        build_cmd.args(["run", "build"]).current_dir(&tmp);
        configure_npm_command(&mut build_cmd, npm);
        let build = build_cmd
            .output()
            .map_err(|err| WebifyError::source(format!("Не удалось запустить npm run build: {err}")))?;
        if !build.status.success() {
            return Err(WebifyError::source(format!(
                "npm run build завершился с ошибкой: {}",
                command_output_excerpt(&build.stdout, &build.stderr)
            )));
        }

        collect_built_files(&tmp)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

fn prepend_env_path(command: &mut std::process::Command, key: &str, dir: &Path) {
    let current = std::env::var_os(key).unwrap_or_default();
    let mut dirs = vec![dir.to_path_buf()];
    dirs.extend(std::env::split_paths(&current));
    if let Ok(joined) = std::env::join_paths(dirs) {
        command.env(key, joined);
    }
}

/// Настраивает окружение мобильного Node.js (Node.js Mobile на Android):
/// библиотека `libnode.so` рядом с лаунчером, Intl-полифилл, esbuild и
/// путь к npm-cli.js для JS-драйвера сборки.
fn configure_mobile_node_env(
    command: &mut std::process::Command,
    runtime: &crate::node_runtime::MobileNodeRuntime,
    cache_dir: &str,
    tmp: &Path,
) {
    command.env("CI", "1");
    command.env("NPM_CONFIG_UPDATE_NOTIFIER", "false");
    command.env("NPM_CONFIG_FUND", "false");
    command.env("NPM_CONFIG_AUDIT", "false");

    let home = tmp.join(".webify-home");
    let _ = std::fs::create_dir_all(&home);
    command.env("HOME", &home);

    let cache = if cache_dir.trim().is_empty() {
        tmp.join(".webify-cache")
    } else {
        Path::new(cache_dir.trim()).join("npm-cache")
    };
    let _ = std::fs::create_dir_all(&cache);
    command.env("NPM_CONFIG_CACHE", &cache);
    command.env("WEBIFY_NPM_CACHE", &cache);

    // Node.js на Android не имеет системной /tmp: задаём TMPDIR внутри
    // доступной приложению временной папки (npm, esbuild и Vite).
    let node_tmp = tmp.join(".webify-tmp");
    let _ = std::fs::create_dir_all(&node_tmp);
    command.env("TMPDIR", &node_tmp);
    command.env("TMP", &node_tmp);
    command.env("TEMP", &node_tmp);

    if !runtime.intl_shim.is_empty() {
        command.env("NODE_OPTIONS", format!("--require {}", runtime.intl_shim));
    }
    if !runtime.esbuild_bin.is_empty() {
        command.env("ESBUILD_BINARY_PATH", &runtime.esbuild_bin);
        command.env("WEBIFY_ESBUILD_BIN", &runtime.esbuild_bin);
    }
    command.env("WEBIFY_NPM_CLI", &runtime.npm_cli);

    if let Some(dir) = Path::new(&runtime.node_bin).parent().filter(|p| !p.as_os_str().is_empty()) {
        // libnode.so лежит в той же папке nativeLibraryDir, что и лаунчер.
        prepend_env_path(command, "LD_LIBRARY_PATH", dir);
        prepend_env_path(command, "PATH", dir);
    }
}

fn build_vite_with_mobile_node(
    project: &BTreeMap<String, Vec<u8>>,
    runtime: &crate::node_runtime::MobileNodeRuntime,
    cache_dir: &str,
) -> Result<BTreeMap<String, Vec<u8>>> {
    use std::process::Command;

    let tmp = make_build_tmp_dir(cache_dir)?;
    let result = (|| -> Result<BTreeMap<String, Vec<u8>>> {
        write_project_files(project, &tmp)?;

        let mut install_cmd = Command::new(&runtime.node_bin);
        install_cmd
            .arg(&runtime.npm_cli)
            .args([
                "install",
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "--loglevel=error",
            ])
            .current_dir(&tmp);
        configure_mobile_node_env(&mut install_cmd, runtime, cache_dir, &tmp);
        let install = install_cmd.output().map_err(|err| {
            WebifyError::source(format!(
                "Не удалось запустить Node.js ({}) для npm install: {err}. \
                 Переустановите приложение или соберите проект вручную \
                 (`npm install && npm run build`) и выберите готовую папку dist (ZIP или папку).",
                runtime.node_bin
            ))
        })?;
        if !install.status.success() {
            return Err(WebifyError::source(format!(
                "npm install завершился с ошибкой: {}",
                command_output_excerpt(&install.stdout, &install.stderr)
            )));
        }

        let mut build_cmd = Command::new(&runtime.node_bin);
        build_cmd
            .arg(&runtime.build_driver)
            .arg(&tmp)
            .current_dir(&tmp);
        configure_mobile_node_env(&mut build_cmd, runtime, cache_dir, &tmp);
        let build = build_cmd.output().map_err(|err| {
            WebifyError::source(format!(
                "Не удалось запустить драйвер сборки Vite через Node.js: {err}. \
                 Соберите проект вручную (`npm install && npm run build`) и выберите \
                 готовую папку dist (ZIP или папку)."
            ))
        })?;
        if !build.status.success() {
            return Err(WebifyError::source(format!(
                "Сборка Vite завершилась с ошибкой: {}",
                command_output_excerpt(&build.stdout, &build.stderr)
            )));
        }

        collect_built_files(&tmp)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// Добавляет в окружение npm-процесса портативный Node.js из папки npm.
/// Это нужно десктопу: `WEBIFY_NPM=~/.webify/runtime/node/bin/npm`, а `npm`
/// запускает Node.js через `#!/usr/bin/env node`.
fn configure_npm_command(command: &mut std::process::Command, npm: &str) {
    command.env("CI", "1");
    command.env("NPM_CONFIG_UPDATE_NOTIFIER", "false");
    if let Some(dir) = Path::new(npm).parent().filter(|p| !p.as_os_str().is_empty()) {
        prepend_env_path(command, "PATH", dir);
        command.env("WEBIFY_NODE_DIR", dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_paths() {
        assert_eq!(sanitize_archive_path("./a/./b.js"), Some("a/b.js".to_string()));
        assert_eq!(sanitize_archive_path("../etc/passwd"), None);
        assert_eq!(sanitize_archive_path("/abs/path"), None);
        assert_eq!(sanitize_archive_path("a/../../b"), None);
        assert_eq!(sanitize_archive_path("C:/x"), None);
        assert_eq!(sanitize_archive_path("C:\\x"), None);
    }

    #[test]
    fn selects_root_with_index() {
        let mut files = BTreeMap::new();
        files.insert("wrapper/app/index.html".to_string(), b"ok".to_vec());
        files.insert("wrapper/app/app.js".to_string(), b"js".to_vec());
        files.insert("wrapper/README.md".to_string(), b"md".to_vec());
        files.insert("__MACOSX/wrapper/app/._index.html".to_string(), b"x".to_vec());
        let extracted = finish_static(SourceKind::Zip, files, Vec::new(), "архиве").unwrap();
        assert_eq!(extracted.entry, "index.html");
        assert!(extracted.files.contains_key("app.js"));
        assert!(!extracted.files.contains_key("README.md"));
    }

    #[test]
    fn static_zip_uses_nested_ready_dist() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<div id="root"></div><script type="module" src="/src/main.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"devDependencies":{"vite":"^6"}}"#.to_vec(),
        );
        files.insert("src/main.tsx".to_string(), b"console.log(1)".to_vec());
        files.insert(
            "dist/index.html".to_string(),
            br#"<script type="module" src="/assets/index-abc.js"></script>"#.to_vec(),
        );
        files.insert("dist/assets/index-abc.js".to_string(), b"console.log('ok')".to_vec());
        let extracted = finish_static(SourceKind::Zip, files, Vec::new(), "архиве").unwrap();
        assert_eq!(extracted.entry, "index.html");
        assert!(extracted.files.contains_key("assets/index-abc.js"));
        assert!(!extracted.files.contains_key("src/main.tsx"));
        assert!(extracted.warnings.iter().any(|w| w.contains("dist/")));
    }

    #[test]
    fn static_zip_rejects_unbuilt_vite_source() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/src/main.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"devDependencies":{"vite":"^6"}}"#.to_vec(),
        );
        files.insert("src/main.tsx".to_string(), b"console.log(1)".to_vec());
        let err = finish_static(SourceKind::Zip, files, Vec::new(), "архиве").unwrap_err();
        let text = err.to_string();
        assert!(text.contains("Google AI Studio"), "{text}");
        assert!(text.contains("npm install"), "{text}");
    }

    #[test]
    fn google_ai_studio_uses_ready_dist_without_node() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/src/main.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"devDependencies":{"vite":"^6"}}"#.to_vec(),
        );
        files.insert("src/main.tsx".to_string(), b"console.log(1)".to_vec());
        files.insert(
            "dist/index.html".to_string(),
            br#"<script type="module" src="/assets/index-abc.js"></script>"#.to_vec(),
        );
        files.insert("dist/assets/index-abc.js".to_string(), b"console.log('ok')".to_vec());
        let extracted =
            finish_google_ai_studio(files, Vec::new(), "архиве", "").unwrap();
        assert_eq!(extracted.kind, SourceKind::GoogleAiStudio);
        assert_eq!(extracted.entry, "index.html");
        assert!(extracted.files.contains_key("assets/index-abc.js"));
        assert!(!extracted.files.contains_key("src/main.tsx"));
    }

    #[test]
    fn google_ai_studio_rejects_legacy_tsx_without_manifest() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/index.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "index.tsx".to_string(),
            b"const x: number = 1; console.log(x);".to_vec(),
        );
        let err =
            finish_google_ai_studio(files, Vec::new(), "архиве", "").unwrap_err();
        let text = err.to_string();
        assert!(text.contains("package.json"), "{text}");
        assert!(text.contains("npm install"), "{text}");
    }

    #[test]
    fn detects_vite_source_project() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/src/main.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"dependencies":{"vite":"^6"}}"#.to_vec(),
        );
        assert!(is_unbuilt_web_source(&files, "index.html"));
        // Готовая сборка Vite не считается исходником.
        files.remove("index.html");
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/assets/index-abc.js"></script>"#.to_vec(),
        );
        assert!(!is_unbuilt_web_source(&files, "index.html"));
    }

    #[cfg(unix)]
    #[test]
    fn builds_vite_project_with_npm_program() {
        use std::os::unix::fs::PermissionsExt;
        let script = std::env::temp_dir().join(format!("webify-fake-npm-{}.sh", std::process::id()));
        std::fs::write(
            &script,
            "#!/bin/sh\nif [ \"$1\" = \"run\" ]; then\n  mkdir -p dist/assets\n  printf '%s' '<h1>built</h1>' > dist/index.html\n  printf '%s' 'console.log(1)' > dist/assets/app.js\nfi\nexit 0\n",
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut project = BTreeMap::new();
        project.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"}}"#.to_vec(),
        );
        project.insert("src/main.tsx".to_string(), b"console.log(1)".to_vec());
        let built = build_vite_with_npm_program(&project, script.to_str().unwrap(), "").unwrap();
        let _ = std::fs::remove_file(&script);
        assert!(built.contains_key("index.html"));
        assert!(built.contains_key("assets/app.js"));
        assert!(!built.contains_key("package.json"));
    }

    #[test]
    fn url_normalization() {
        let extracted = extract(SourceKind::Url, "example.com/app").unwrap();
        assert_eq!(extracted.start_url, "https://example.com/app");
        assert_eq!(extracted.launch_mode, "url");
        assert!(extracted.files.contains_key("index.html"));
    }

    #[test]
    fn inline_html() {
        let extracted = extract(SourceKind::Html, "<h1>Hi</h1>").unwrap();
        assert!(extracted.files.contains_key("index.html"));
    }

    #[test]
    fn offline_page_replaces_and_escapes_url() {
        let page = offline_fallback_page("https://example.com/?a=1&b=\"x\"");
        assert!(!page.contains("{{URL_HREF}}"));
        assert!(page.contains("https://example.com/?a=1&amp;b=&quot;x&quot;"));
        assert!(!page.contains("&b=\"x\""));
        // Два места подстановки: текст адреса и href кнопки «Повторить».
        assert_eq!(page.matches("https://example.com/?a=1&amp;b=&quot;x&quot;").count(), 2);
        assert!(page.contains("Material 3 Expressive"));
        // Вёрстка самодостаточна: без внешних шрифтов, скриптов и картинок.
        assert!(!page.contains("<script"));
        assert!(!page.contains("http://fonts."));
    }
}
