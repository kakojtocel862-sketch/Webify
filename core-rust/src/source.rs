//! Извлечение исходников приложения: URL, одиночный HTML, ZIP или папка.
//!
//! Для ZIP и папок действует «умная» логика Google AI Studio-экспорта:
//! архив может содержать обёртку из нескольких папок, мусор (`__MACOSX`,
//! `node_modules`, `.git`, `Thumbs.db`), поэтому мы ищем `index.html`,
//! выбираем наиболее вероятный корень проекта и отбрасываем всё лишнее.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::config::{html_escape, normalize_url, sanitize_entry};
use crate::error::{Result, WebifyError};
use crate::types::{BuildMode, SourceKind};

/// Встроенный веб-рантайм для сборки Google AI Studio / Vite прямо в WebView,
/// когда Node.js/npm недоступны (например, в Android-приложении Webify).
const WEBIFY_BABEL_JS: &[u8] = include_bytes!("../assets/web-runtime/babel.min.js");
const WEBIFY_LOADER_JS: &[u8] = include_bytes!("../assets/web-runtime/loader.js");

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

/// Главная точка входа `SourceExtractor` (режим по умолчанию — RustOffline).
pub fn extract(kind: SourceKind, source: &str) -> Result<ExtractedSource> {
    extract_with_options(kind, source, BuildMode::default(), "")
}

/// Извлекает исходники с выбором способа сборки исходных Vite/AI Studio
/// проектов, когда npm недоступен.
pub fn extract_with_options(
    kind: SourceKind,
    source: &str,
    build_mode: BuildMode,
    cache_dir: &str,
) -> Result<ExtractedSource> {
    match kind {
        SourceKind::Url => extract_url(source),
        SourceKind::Html => extract_html(source),
        SourceKind::Zip => extract_zip(Path::new(source.trim()), build_mode, cache_dir),
        SourceKind::Folder => extract_folder(Path::new(source.trim()), build_mode, cache_dir),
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

fn extract_zip(path: &Path, build_mode: BuildMode, cache_dir: &str) -> Result<ExtractedSource> {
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

    finish_local_with_options(
        SourceKind::Zip,
        raw_files,
        warnings,
        "архиве",
        build_mode,
        cache_dir,
    )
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

fn extract_folder(root: &Path, build_mode: BuildMode, cache_dir: &str) -> Result<ExtractedSource> {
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

    finish_local_with_options(
        SourceKind::Folder,
        files,
        warnings,
        "папке",
        build_mode,
        cache_dir,
    )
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
/// глубине — папке с наибольшим числом файлов.
#[cfg(test)]
fn finish_local(
    kind: SourceKind,
    files: BTreeMap<String, Vec<u8>>,
    warnings: Vec<String>,
    where_: &str,
) -> Result<ExtractedSource> {
    finish_local_with_options(kind, files, warnings, where_, BuildMode::default(), "")
}

fn finish_local_with_options(
    kind: SourceKind,
    files: BTreeMap<String, Vec<u8>>,
    mut warnings: Vec<String>,
    where_: &str,
    build_mode: BuildMode,
    cache_dir: &str,
) -> Result<ExtractedSource> {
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
            warnings.push(format!(
                "index.html не найден; точкой входа выбран первый подходящий HTML-файл"
            ));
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

    if root_prefix.is_empty() {
        // Если папок-обёрток нет, но файлов вне корня не бывает — всё на месте.
    } else if dropped > 0 {
        warnings.push(format!(
            "Корень проекта определён как «{}»: файлы вне него ({dropped} шт.) проигнорированы",
            root_prefix.trim_end_matches('/')
        ));
    }

    // Защита от index.html, оказавшегося, например, «foo.htm»: приводим
    // entry к нормализованному виду (без ведущих слэшей).
    let mut entry = sanitize_entry(&entry);
    if !result.contains_key(&entry) {
        // На всякий случай: если по какой-то причине файла нет — ошибка.
        return Err(WebifyError::source(format!(
            "Не удалось определить точку входа в {where_} (ожидался «{entry}»)"
        )));
    }

    // Экспорт Google AI Studio / Vite часто содержит и исходник в корне
    // (index.html → /src/main.tsx), и готовую сборку в dist/. Предпочитаем
    // dist: иначе WebView получает TSX и показывает белый экран.
    if is_unbuilt_web_source(&result, &entry) {
        let built_dir = ["dist", "build", "out"]
            .into_iter()
            .find(|dir| result.contains_key(&format!("{dir}/index.html")));
        if let Some(dir) = built_dir {
            let prefix = format!("{dir}/");
            let mut built = BTreeMap::new();
            for (path, data) in result {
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
                result = built;
                entry = "index.html".to_string();
            } else {
                return Err(WebifyError::source(format!(
                    "В «{dir}/index.html» не удалось найти готовую сборку"
                )));
            }
        }
    }

    if is_unbuilt_web_source(&result, &entry) {
        if package_has_build_script(&result) {
            match build_vite_with_npm(&result) {
                Ok(built) => {
                    warnings.push(
                        "Проект Vite/Google AI Studio собран автоматически (npm run build)"
                            .to_string(),
                    );
                    result = built;
                    entry = "index.html".to_string();
                }
                Err(npm_err) => {
                    // На Android (и на машинах без Node.js) npm обычно
                    // отсутствует. Вместо отказа собираем исходники
                    // встроенным бандлером Webify.
                    match build_runtime_fallback(&result, &entry, build_mode, cache_dir) {
                        Ok((built, extra_warnings)) => {
                            let label = match build_mode {
                                BuildMode::RustOffline => {
                                    "встроенный Rust-сборщик Webify (oxc + esm.sh)"
                                }
                                BuildMode::BabelOnline => {
                                    "встроенный веб-рантайм Webify (Babel + esm.sh)"
                                }
                            };
                            warnings.push(format!(
                                "npm-сборка недоступна ({npm_err}) — использован {label}"
                            ));
                            warnings.extend(extra_warnings);
                            result = built;
                        }
                        Err(runtime_err) => {
                            return Err(WebifyError::source(format!(
                                "{npm_err}. Соберите проект командой `npm install && npm run build` \
                                 и выберите папку `dist` (или её ZIP). \
                                 Встроенная сборка тоже не сработала: {runtime_err}"
                            )));
                        }
                    }
                }
            }
        } else {
            // Легаси-экспорт Google AI Studio без package.json:
            // `<script type="module" src="/index.tsx">`. Поддерживаем оба
            // режима — Rust-компиляция (по умолчанию) или Babel-рантайм.
            match build_runtime_fallback(&result, &entry, build_mode, cache_dir) {
                Ok((built, extra_warnings)) => {
                    warnings.push(
                        "Исходный проект Google AI Studio / TypeScript собран встроенным \
                         сборщиком Webify (без npm)"
                            .to_string(),
                    );
                    warnings.extend(extra_warnings);
                    result = built;
                }
                Err(runtime_err) => {
                    return Err(WebifyError::source(format!(
                        "Не удалось собрать исходный проект Google AI Studio / TypeScript: \
                         {runtime_err}. Соберите проект (`npm install && npm run build`) \
                         и выберите папку `dist` или её ZIP."
                    )));
                }
            }
        }
    }

    Ok(ExtractedSource {
        kind,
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

fn normalize_runtime_script_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    let without_query = trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    let clean = without_query
        .strip_prefix("./")
        .unwrap_or(without_query)
        .trim_start_matches('/');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn package_uses_tailwind(files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let pkg = package_json(files)?;
    for section in ["dependencies", "devDependencies"] {
        if let Some(version) = pkg
            .get(section)
            .and_then(|v| v.as_object())
            .and_then(|deps| deps.get("tailwindcss"))
            .and_then(|v| v.as_str())
        {
            return Some(version.to_string());
        }
    }
    None
}

/// Переписывает index.html исходного Vite/AI Studio проекта так, чтобы вместо
/// `/src/main.tsx` загружался встроенный рантайм Webify.
fn rewrite_entry_for_web_runtime(
    html: &str,
    project: &BTreeMap<String, Vec<u8>>,
) -> Result<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() + 512);
    let mut cursor = 0usize;
    let mut search_from = 0usize;
    let mut replaced = false;

    while let Some(rel) = lower[search_from..].find("<script") {
        let start = search_from + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        search_from = end;
        if replaced {
            continue;
        }
        let tag = &html[start..end];
        let Some(src) = html_attr(tag, "src") else {
            continue;
        };
        let Some(module_path) = normalize_runtime_script_path(&src) else {
            continue;
        };
        let module_lower = module_path.to_ascii_lowercase();
        let is_script = [".tsx", ".ts", ".jsx", ".js", ".mjs"]
            .iter()
            .any(|ext| module_lower.ends_with(ext));
        if !is_script || !project.contains_key(&module_path) {
            continue;
        }

        out.push_str(&html[cursor..start]);
        let entry_json = serde_json::to_string(&module_path)
            .unwrap_or_else(|_| "\"src/main.tsx\"".to_string());
        out.push_str("<script>window.__WEBIFY_ENTRY__=");
        out.push_str(&entry_json);
        out.push_str(";window.__WEBIFY_ENV__={MODE:\"production\",DEV:false,PROD:true};</script>");
        if !lower.contains("tailwindcss") {
            if let Some(version) = package_uses_tailwind(project) {
                if version.trim_start_matches(['^', '~', 'v', ' ']).starts_with('4') {
                    out.push_str(
                        "<script src=\"https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4\"></script>",
                    );
                } else {
                    out.push_str("<script src=\"https://cdn.tailwindcss.com\"></script>");
                }
            }
        }
        out.push_str("<script src=\"/__webify/babel.min.js\"></script>");
        out.push_str("<script type=\"module\" src=\"/__webify/loader.js\"></script>");
        cursor = end;
        replaced = true;
    }

    if !replaced {
        return Err(WebifyError::source(
            "в index.html не найден модульный скрипт исходников для встроенного рантайма",
        ));
    }
    out.push_str(&html[cursor..]);
    Ok(out)
}

/// Собирает исходный проект выбранным встроенным способом.
fn build_runtime_fallback(
    project: &BTreeMap<String, Vec<u8>>,
    entry: &str,
    mode: BuildMode,
    cache_dir: &str,
) -> Result<(BTreeMap<String, Vec<u8>>, Vec<String>)> {
    match mode {
        BuildMode::BabelOnline => build_vite_runtime_fallback(project, entry)
            .map(|files| (files, Vec::new())),
        BuildMode::RustOffline => {
            let cache = cache_dir.trim();
            let cache_path = if cache.is_empty() {
                None
            } else {
                Some(Path::new(cache))
            };
            let bundle = crate::offline_bundle::build_offline_bundle(project, entry, cache_path)?;
            Ok((bundle.files, bundle.warnings))
        }
    }
}

/// Упаковывает исходный AI Studio/Vite-проект без npm: исходники остаются
/// рядом, а в `index.html` подключается рантайм, компилирующий TS/TSX в
/// WebView через Babel standalone. Внешние пакеты резолвятся через esm.sh.
fn build_vite_runtime_fallback(
    project: &BTreeMap<String, Vec<u8>>,
    entry: &str,
) -> Result<BTreeMap<String, Vec<u8>>> {
    let entry_key = if project.contains_key(entry) {
        entry.to_string()
    } else if project.contains_key("index.html") {
        "index.html".to_string()
    } else {
        return Err(WebifyError::source(
            "не найден index.html для встроенного веб-рантайма",
        ));
    };
    let html = String::from_utf8_lossy(&project[&entry_key]);
    let rewritten = rewrite_entry_for_web_runtime(&html, project)?;
    let mut files = project.clone();
    files.insert(entry_key, rewritten.into_bytes());
    files.insert("__webify/babel.min.js".to_string(), WEBIFY_BABEL_JS.to_vec());
    files.insert("__webify/loader.js".to_string(), WEBIFY_LOADER_JS.to_vec());
    Ok(files)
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

/// Собирает Vite/AI Studio проект через локальный npm и возвращает файлы
/// из `dist/` (или `build/`, `out/`) как готовую статическую площадку.
fn build_vite_with_npm(project: &BTreeMap<String, Vec<u8>>) -> Result<BTreeMap<String, Vec<u8>>> {
    let npm = std::env::var("WEBIFY_NPM")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "npm.cmd".to_string()
            } else {
                "npm".to_string()
            }
        });
    build_vite_with_npm_program(project, &npm)
}

fn build_vite_with_npm_program(
    project: &BTreeMap<String, Vec<u8>>,
    npm: &str,
) -> Result<BTreeMap<String, Vec<u8>>> {
    use std::process::Command;

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!(
        "webify-npm-build-{}-{nanos}",
        std::process::id()
    ));
    let result = (|| -> Result<BTreeMap<String, Vec<u8>>> {
        std::fs::create_dir_all(&tmp).map_err(|err| {
            WebifyError::source(format!("Не удалось создать временную папку для сборки: {err}"))
        })?;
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

        let mut install_cmd = Command::new(npm);
        install_cmd
            .args(["install", "--no-audit", "--no-fund", "--loglevel=error"])
            .current_dir(&tmp);
        configure_npm_command(&mut install_cmd, npm);
        let install = install_cmd.output().map_err(|err| {
            WebifyError::source(format!(
                "npm недоступен ({err}). Установите Node.js или соберите проект вручную"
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
            "npm run build завершился, но не создал dist/index.html",
        ))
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
    let npm_path = Path::new(npm);
    let Some(dir) = npm_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    else {
        return;
    };
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = vec![dir.to_path_buf()];
    dirs.extend(std::env::split_paths(&path_var));
    if let Ok(joined) = std::env::join_paths(dirs) {
        command.env("PATH", joined);
    }
    command.env("WEBIFY_NODE_DIR", dir);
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
        let extracted = finish_local(SourceKind::Zip, files, Vec::new(), "архиве").unwrap();
        assert_eq!(extracted.entry, "index.html");
        assert!(extracted.files.contains_key("app.js"));
        assert!(!extracted.files.contains_key("README.md"));
    }

    #[test]
    fn prefers_nested_vite_dist_over_source_entry() {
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
        let extracted = finish_local(SourceKind::Zip, files, Vec::new(), "архиве").unwrap();
        assert_eq!(extracted.entry, "index.html");
        assert!(extracted.files.contains_key("assets/index-abc.js"));
        assert!(!extracted.files.contains_key("src/main.tsx"));
        assert!(extracted.warnings.iter().any(|w| w.contains("dist/")));
    }

    #[test]
    fn bundles_legacy_tsx_ai_studio_source_with_rust_offline() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/index.tsx"></script>"#.to_vec(),
        );
        files.insert(
            "index.tsx".to_string(),
            b"const x: number = 1; console.log(x);".to_vec(),
        );
        let extracted = finish_local(SourceKind::Zip, files, Vec::new(), "архиве").unwrap();
        let html = String::from_utf8(extracted.files["index.html"].clone()).unwrap();
        assert!(html.contains("/index.js"));
        assert!(html.contains("globalThis.__WEBIFY_ENV__"));
        let js = String::from_utf8(extracted.files["index.js"].clone()).unwrap();
        assert!(js.contains("const x = 1"));
        assert!(!extracted.files.contains_key("index.tsx"));
        assert!(extracted.warnings.iter().any(|w| w.contains("Rust") || w.contains("сборщиком")));
    }

    #[test]
    fn babel_online_mode_keeps_embedded_runtime_for_legacy_tsx() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<script type="module" src="/index.tsx"></script>"#.to_vec(),
        );
        files.insert("index.tsx".to_string(), b"const x: number = 1;".to_vec());
        let extracted = finish_local_with_options(
            SourceKind::Zip,
            files,
            Vec::new(),
            "архиве",
            BuildMode::BabelOnline,
            "",
        )
        .unwrap();
        let html = String::from_utf8(extracted.files["index.html"].clone()).unwrap();
        assert!(html.contains("/__webify/babel.min.js"));
        assert!(html.contains("/__webify/loader.js"));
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
        let built = build_vite_with_npm_program(&project, script.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&script);
        assert!(built.contains_key("index.html"));
        assert!(built.contains_key("assets/app.js"));
        assert!(!built.contains_key("package.json"));
    }

    #[test]
    fn builds_vite_project_with_embedded_runtime_fallback() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<!doctype html><html><head><title>AI Studio App</title></head><body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"dependencies":{"react":"^19.0.0","react-dom":"^19.0.0","tailwindcss":"^4.0.0"}}"#.to_vec(),
        );
        files.insert(
            "src/main.tsx".to_string(),
            b"import React from 'react'; import { createRoot } from 'react-dom/client'; import App from './App'; import './index.css'; createRoot(document.getElementById('root')!).render(<App />);".to_vec(),
        );
        files.insert(
            "src/App.tsx".to_string(),
            b"export default function App() { return <h1>Hello</h1>; }".to_vec(),
        );
        files.insert("src/index.css".to_string(), br#"@import "tailwindcss";"#.to_vec());

        let built = build_vite_runtime_fallback(&files, "index.html").unwrap();
        let html = String::from_utf8(built["index.html"].clone()).unwrap();
        assert!(html.contains("window.__WEBIFY_ENTRY__=\"src/main.tsx\""));
        assert!(html.contains("/__webify/babel.min.js"));
        assert!(html.contains("/__webify/loader.js"));
        assert!(html.contains("@tailwindcss/browser@4"));
        assert!(!html.contains("src=\"/src/main.tsx\""));
        assert!(built.contains_key("src/App.tsx"));
        assert!(built.contains_key("src/index.css"));
        assert!(built.contains_key("__webify/babel.min.js"));
        assert!(built.contains_key("__webify/loader.js"));
    }

    #[test]
    fn runtime_fallback_errors_without_module_script() {
        let mut files = BTreeMap::new();
        files.insert("index.html".to_string(), b"<html><body>no script</body></html>".to_vec());
        let err = build_vite_runtime_fallback(&files, "index.html").unwrap_err();
        assert!(err.to_string().contains("модульный скрипт"));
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
