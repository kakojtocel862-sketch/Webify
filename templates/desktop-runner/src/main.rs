//! Webify desktop runner.
//!
//! Один и тот же исходник собирается под Windows (WebView2), Linux
//! (WebKitGTK 4.1) и macOS (WKWebView). В конец готового бинарника
//! `webify-core` дописывает ZIP-оверлей:
//!
//! ```text
//! [ ZIP-байты ][ zip_len: u64 LE ][ b"WEBIFY_ZIP_OVERLAY" ]
//! ```
//!
//! Внутри ZIP лежат `app_config.json`, файлы сайта в `www/<путь>` и
//! (необязательно) `icon.rgba` — иконка окна. Если оверлея нет (запуск
//! «голого» раннера), показывается встроенная демо-страница.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

use serde::Deserialize;

mod updater;

const OVERLAY_MAGIC: &[u8; 18] = b"WEBIFY_ZIP_OVERLAY";
const ICON_MAGIC: &[u8; 4] = b"WICN";
const FALLBACK_HTML: &str = include_str!("fallback.html");

/// Предел размера ZIP-оверлея, чтобы случайный мусор в конце файла не
/// заставил раннер выделить гигабайты памяти.
const MAX_OVERLAY_BYTES: u64 = 1024 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Конфигурация (та же схема, что у Android-шаблона и webify-core)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct Permissions {
    camera: bool,
    microphone: bool,
    geolocation: bool,
    notifications: bool,
    clipboard: bool,
    downloads: bool,
}

impl Default for Permissions {
    fn default() -> Self {
        Self {
            camera: false,
            microphone: false,
            geolocation: false,
            notifications: false,
            clipboard: true,
            downloads: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct DesktopOptions {
    width: u32,
    height: u32,
    min_width: u32,
    min_height: u32,
    resizable: bool,
    center: bool,
    always_on_top: bool,
}

impl Default for DesktopOptions {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 800,
            min_width: 360,
            min_height: 480,
            resizable: true,
            center: true,
            always_on_top: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct UpdateOptions {
    /// Ссылка на JSON-манифест обновлений; пусто — проверка выключена.
    url: String,
}

impl Default for UpdateOptions {
    fn default() -> Self {
        Self { url: String::new() }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct Config {
    schema_version: u32,
    app_name: String,
    package_id: String,
    version_name: String,
    version_code: u32,
    source_kind: String,
    launch_mode: String,
    start_url: String,
    entry: String,
    theme_color: String,
    background_color: String,
    fullscreen: bool,
    allow_zoom: bool,
    allow_devtools: bool,
    open_external_links_in_browser: bool,
    permissions: Permissions,
    desktop: DesktopOptions,
    update: UpdateOptions,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            app_name: "Webify".to_string(),
            package_id: "org.webify.app".to_string(),
            version_name: "1.0.0".to_string(),
            version_code: 1,
            source_kind: "folder".to_string(),
            launch_mode: "local".to_string(),
            start_url: String::new(),
            entry: "index.html".to_string(),
            theme_color: "#006A60".to_string(),
            background_color: "#F4FBF7".to_string(),
            fullscreen: false,
            allow_zoom: false,
            allow_devtools: false,
            open_external_links_in_browser: true,
            permissions: Permissions::default(),
            desktop: DesktopOptions::default(),
            update: UpdateOptions::default(),
        }
    }
}

impl Config {
    fn normalize(&mut self) {
        let entry = self.entry.trim().trim_start_matches('/').trim();
        self.entry = if entry.is_empty() {
            "index.html".to_string()
        } else {
            entry.to_string()
        };
        if self.app_name.trim().is_empty() {
            self.app_name = "Webify".to_string();
        }
        if self.launch_mode != "url" {
            self.launch_mode = "local".to_string();
        }
        if self.start_url.trim().is_empty() {
            self.launch_mode = "local".to_string();
        }
        if self.desktop.width < 320 {
            self.desktop.width = 320;
        }
        if self.desktop.height < 240 {
            self.desktop.height = 240;
        }
        self.desktop.min_width = self.desktop.min_width.min(self.desktop.width).max(200);
        self.desktop.min_height = self.desktop.min_height.min(self.desktop.height).max(160);

        // Проверка обновлений работает только по http(s)-ссылке; пустое
        // или некорректное значение её выключает.
        let raw_update = self.update.url.trim();
        self.update.url = match url::Url::parse(raw_update) {
            Ok(parsed)
                if matches!(parsed.scheme(), "http" | "https")
                    && parsed.host_str().is_some() =>
            {
                parsed.to_string()
            }
            _ => String::new(),
        };
    }

    fn is_url_mode(&self) -> bool {
        self.launch_mode == "url" && !self.start_url.trim().is_empty()
    }

    fn start_url_host(&self) -> Option<String> {
        url::Url::parse(&self.start_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
    }
}

// ---------------------------------------------------------------------------
// Разбор ZIP-оверлея
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct IconData {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

struct Bundle {
    config: Config,
    /// Файлы сайта: ключ — путь относительно корня `www/`, без ведущего `/`.
    files: BTreeMap<String, Vec<u8>>,
    icon: Option<IconData>,
}

impl Bundle {
    fn from_embedded() -> Self {
        let mut config = Config::default();
        config.normalize();
        Self {
            config,
            files: BTreeMap::new(),
            icon: None,
        }
    }

    fn load() -> Self {
        match read_overlay_bytes() {
            Some(bytes) => match parse_overlay(&bytes) {
                Some(bundle) => bundle,
                None => Bundle::from_embedded(),
            },
            None => Bundle::from_embedded(),
        }
    }
}

/// Читает ZIP-хвост из конца текущего исполняемого файла.
fn read_overlay_bytes() -> Option<Vec<u8>> {
    let exe = std::env::current_exe().ok()?;
    let mut file = std::fs::File::open(&exe).ok()?;
    let file_len = file.metadata().ok()?.len();

    const TRAILER: u64 = 18 + 8;
    if file_len < TRAILER {
        return None;
    }

    file.seek(SeekFrom::Start(file_len - TRAILER)).ok()?;
    let mut tail = [0u8; 26];
    file.read_exact(&mut tail).ok()?;
    if &tail[8..] != OVERLAY_MAGIC {
        return None;
    }
    let zip_len = u64::from_le_bytes(tail[..8].try_into().ok()?);
    if zip_len == 0 || zip_len > MAX_OVERLAY_BYTES || zip_len > file_len - TRAILER {
        return None;
    }

    file.seek(SeekFrom::Start(file_len - TRAILER - zip_len)).ok()?;
    let mut bytes = vec![0u8; zip_len as usize];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn parse_overlay(bytes: &[u8]) -> Option<Bundle> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut config_raw: Option<String> = None;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut icon_raw: Option<Vec<u8>> = None;

    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.name().replace('\\', "/");
        let name = name.trim_start_matches("./").to_string();

        if name == "app_config.json" {
            let mut s = String::new();
            if entry.read_to_string(&mut s).is_ok() {
                config_raw = Some(s);
            }
        } else if name == "icon.rgba" {
            let mut buf = Vec::new();
            if entry.read_to_end(&mut buf).is_ok() {
                icon_raw = Some(buf);
            }
        } else if let Some(rel) = name.strip_prefix("www/") {
            if rel.is_empty() || rel.ends_with('/') || !is_safe_relative_path(rel) {
                continue;
            }
            let mut buf = Vec::new();
            if entry.read_to_end(&mut buf).is_ok() {
                files.insert(rel.to_string(), buf);
            }
        }
    }

    let mut config: Config = config_raw
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    config.normalize();

    // Если в оверлее нет ни одного файла сайта, но режим локальный —
    // оставляем пустую карту: обработчик покажет встроенную демо-страницу.
    let icon = icon_raw.as_deref().and_then(parse_icon);

    Some(Bundle {
        config,
        files,
        icon,
    })
}

fn is_safe_relative_path(rel: &str) -> bool {
    if rel.starts_with('/') || rel.contains('\0') {
        return false;
    }
    rel.split('/').all(|seg| {
        !seg.is_empty() && seg != "." && seg != ".." && !seg.contains(':') && !seg.contains('\\')
    })
}

/// `icon.rgba` = `"WICN"` + width (u32 LE) + height (u32 LE) + RGBA8 (сверху вниз).
fn parse_icon(bytes: &[u8]) -> Option<IconData> {
    if bytes.len() < 12 || &bytes[..4] != ICON_MAGIC {
        return None;
    }
    let width = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if bytes.len() != 12 + expected {
        return None;
    }
    Some(IconData {
        width,
        height,
        rgba: bytes[12..].to_vec(),
    })
}

// ---------------------------------------------------------------------------
// Протокол `app://` и MIME-типы
// ---------------------------------------------------------------------------

fn encode_path_segments(path: &str) -> String {
    use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
    const SEGMENT: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'%')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'`')
        .add(b'{')
        .add(b'}')
        .add(b'[')
        .add(b']')
        .add(b'^')
        .add(b'|')
        .add(b'\\');
    path.split('/')
        .map(|seg| utf8_percent_encode(seg, SEGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn mime_for(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    // Если точки в имени нет, `rsplit` вернёт всё имя — не считаем его расширением.
    if !lower.contains('.') {
        return "application/octet-stream";
    }
    match ext {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "map" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "wasm" => "application/wasm",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        _ => "application/octet-stream",
    }
}

struct Site {
    files: BTreeMap<String, Vec<u8>>,
    entry: String,
}

impl Site {
    fn resolve(&self, request_path: &str) -> Option<(String, &[u8])> {
        let decoded = percent_encoding::percent_decode_str(request_path).decode_utf8_lossy();
        let normalized = decoded.replace('\\', "/");
        let mut rel = normalized.trim_start_matches('/').to_string();
        if rel.is_empty() {
            rel = self.entry.clone();
        }

        let mut candidates: Vec<String> = Vec::new();
        candidates.push(rel.clone());
        if rel.ends_with('/') {
            candidates.push(format!("{}index.html", rel));
        } else {
            candidates.push(format!("{rel}/index.html"));
        }
        // Некоторые сборщики (Vite/AI Studio) ссылаются на корневые пути
        // вида `/assets/app.js` или `/src/main.tsx` — пробуем и от корня.
        for candidate in &candidates {
            if let Some(data) = self.files.get(candidate) {
                return Some((candidate.clone(), data.as_slice()));
            }
        }

        // SPA-fallback: путь без расширения (например `/settings` или `/`)
        // отдаём как entry (index.html), а отсутствующие ассеты — 404.
        let last_segment = rel.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let looks_like_file = last_segment.contains('.');
        if !looks_like_file {
            if let Some(data) = self.files.get(&self.entry) {
                return Some((self.entry.clone(), data.as_slice()));
            }
        }
        None
    }
}

fn serve_request(site: &Site, request_path: &str) -> wry::http::Response<Cow<'static, [u8]>> {
    match site.resolve(request_path) {
        Some((path, data)) => {
            let body: Cow<'static, [u8]> = Cow::Owned(data.to_vec());
            wry::http::Response::builder()
                .status(200)
                .header("Content-Type", mime_for(&path))
                .header("Cache-Control", "no-cache")
                .header("Access-Control-Allow-Origin", "*")
                .header("X-Content-Type-Options", "nosniff")
                .body(body)
                .unwrap_or_else(|_| empty_response(500))
        }
        None => {
            if site.files.is_empty() {
                // Нет ни одного файла сайта — показываем встроенную демо-страницу.
                wry::http::Response::builder()
                    .status(200)
                    .header("Content-Type", "text/html; charset=utf-8")
                    .header("Cache-Control", "no-cache")
                    .body(Cow::Borrowed(FALLBACK_HTML.as_bytes()))
                    .unwrap_or_else(|_| empty_response(500))
            } else {
                wry::http::Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(Cow::Borrowed(b"404 Not Found" as &'static [u8]))
                    .unwrap_or_else(|_| empty_response(500))
            }
        }
    }
}

fn empty_response(status: u16) -> wry::http::Response<Cow<'static, [u8]>> {
    let mut response = wry::http::Response::new(Cow::Borrowed(b"" as &'static [u8]));
    *response.status_mut() = wry::http::StatusCode::from_u16(status)
        .unwrap_or(wry::http::StatusCode::INTERNAL_SERVER_ERROR);
    response
}

// ---------------------------------------------------------------------------
// Навигация, внешние ссылки, разрешения
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct NavPolicy {
    url_mode: bool,
    allowed_host: Option<String>,
    open_external_in_browser: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavAction {
    /// Открыть внутри приложения (в том же WebView).
    InApp,
    /// Открыть в системном браузере и не пускать в WebView.
    External,
    /// Запретить переход.
    Deny,
}

impl NavPolicy {
    fn decide(&self, raw_url: &str) -> NavAction {
        let parsed = match url::Url::parse(raw_url) {
            Ok(u) => u,
            Err(_) => return NavAction::Deny,
        };
        let scheme = parsed.scheme().to_ascii_lowercase();

        // Ресурсы самого приложения (custom protocol `app`).
        if scheme == "app" {
            return NavAction::InApp;
        }
        if (scheme == "http" || scheme == "https") {
            if parsed.host_str().map(|h| h.eq_ignore_ascii_case("app.localhost")).unwrap_or(false) {
                return NavAction::InApp;
            }
        }

        match scheme.as_str() {
            "about" | "data" | "blob" | "javascript" => NavAction::InApp,
            "file" => NavAction::Deny,
            "http" | "https" => {
                if self.url_mode {
                    if let Some(allowed) = &self.allowed_host {
                        if let Some(host) = parsed.host_str() {
                            let host = host.to_ascii_lowercase();
                            if host == *allowed || host.ends_with(&format!(".{allowed}")) {
                                return NavAction::InApp;
                            }
                        }
                    }
                }
                if self.open_external_in_browser {
                    NavAction::External
                } else {
                    NavAction::InApp
                }
            }
            // mailto:, tel:, intent:, sms:, market: и прочие схемы — наружу.
            _ => NavAction::External,
        }
    }
}

/// Открывает URL в системном браузере / обработчике по умолчанию.
fn open_external(raw_url: &str) {
    #[cfg(target_os = "windows")]
    {
        // `start` — встроенная команда cmd; пустой заголовок обязателен,
        // иначе `start "https://..."` примет URL за заголовок окна.
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", raw_url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(raw_url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(raw_url).spawn();
    }
}

// ---------------------------------------------------------------------------
// Ошибки и проверка WebView2
// ---------------------------------------------------------------------------

fn show_error(message: &str) {
    eprintln!("Webify: {message}");
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let title: Vec<u16> = "Webify\0".encode_utf16().collect();
        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn fatal(message: &str) -> ! {
    show_error(message);
    std::process::exit(1);
}

/// На Windows проверяет, что установлен Microsoft Edge WebView2 Runtime.
#[cfg(target_os = "windows")]
fn ensure_webview2() -> Result<(), String> {
    match wry::webview_version() {
        Ok(_version) => Ok(()),
        Err(_err) => Err(
            "Для работы этого приложения нужен компонент Microsoft Edge WebView2 Runtime.\n\n\
             Скачайте и установите его по адресу:\n\
             https://developer.microsoft.com/microsoft-edge/webview2/\n\n\
             После установки запустите приложение снова."
                .to_string(),
        ),
    }
}

#[cfg(not(target_os = "windows"))]
fn ensure_webview2() -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Обновления
// ---------------------------------------------------------------------------

const UPDATE_INSTALL_PATH: &str = "/__webify_update__/install";
const UPDATE_DISMISS_PATH: &str = "/__webify_update__/dismiss";

/// События, которые фоновые потоки обновления шлют в цикл событий окна.
enum UserEvent {
    /// Проверка нашла новую версию — показать оверлей.
    ShowUpdate(updater::UpdateInfo),
    /// Пользователь нажал «Обновить» / «Повторить».
    Install,
    /// Пользователь закрыл предложение обновления.
    Dismiss,
    /// Статус установки для оверлея (`kind`: `"progress"` или `"error"`).
    Status { kind: &'static str, message: String },
    /// Попытка установки не удалась — можно повторить.
    Failed,
    /// Установка завершена: перезапустить приложение или выйти.
    Applied(updater::ApplyAction),
}

/// Пустой ответ с CORS-заголовком (используется, если оверлей сообщает о
/// согласии через `app://`, а не через `window.ipc`).
fn update_protocol_response() -> wry::http::Response<Cow<'static, [u8]>> {
    wry::http::Response::builder()
        .status(204)
        .header("Access-Control-Allow-Origin", "*")
        .body(Cow::Borrowed(b"" as &'static [u8]))
        .unwrap_or_else(|_| empty_response(204))
}

/// JavaScript, который рисует в странице оверлей с предложением обновления
/// (в shadow DOM, чтобы не зависеть от стилей сайта) и связывается с
/// раннером через `window.ipc` (запасной путь — `app://`).
fn overlay_script(info: &updater::UpdateInfo, app_name: &str) -> String {
    let data = serde_json::json!({
        "appName": app_name,
        "versionName": info.version_name,
        "versionCode": info.version_code,
        "notes": info.notes,
    })
    .to_string();

    let head = r#"(function () {
  var DATA = "#;
    let tail = r#";
  function start() {
    try {
      if (window.__webifyUpdateOverlay) return;
      var host = document.createElement('div');
      host.id = '__webify_update_host__';
      host.style.cssText = 'all: initial; position: fixed; top: 0; right: 0; bottom: 0; left: 0; z-index: 2147483647;';
      var root = host;
      try {
        if (host.attachShadow) root = host.attachShadow({ mode: 'open' });
      } catch (e) { root = host; }
      root.innerHTML = [
        '<style>',
        '* { box-sizing: border-box; }',
        '.wf-backdrop { position: fixed; top: 0; right: 0; bottom: 0; left: 0; display: flex; align-items: center; justify-content: center; padding: 24px; background: rgba(6, 20, 17, 0.5); font-family: system-ui, -apple-system, "Segoe UI", Roboto, Arial, sans-serif; }',
        '.wf-card { width: 430px; max-width: 100%; max-height: 100%; overflow: auto; padding: 26px 24px 20px; border-radius: 28px; background: #F4FBF7; color: #0B1C18; box-shadow: 0 24px 64px rgba(0, 0, 0, 0.32); }',
        '.wf-kicker { display: inline-block; padding: 4px 10px; margin-bottom: 12px; border-radius: 999px; background: #CDEDE3; color: #00382F; font-size: 11px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; }',
        '.wf-title { margin: 0 0 6px; font-size: 24px; line-height: 1.2; font-weight: 650; }',
        '.wf-sub { margin: 0; font-size: 14px; line-height: 1.4; color: rgba(11, 28, 24, 0.72); overflow-wrap: anywhere; }',
        '.wf-notes { margin: 16px 0 0; padding: 12px 14px; border-radius: 16px; background: #FFFFFF; font-size: 14px; line-height: 1.45; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 180px; overflow: auto; }',
        '.wf-notes[hidden] { display: none; }',
        '.wf-status { margin: 14px 0 0; font-size: 13px; line-height: 1.4; color: #006A60; overflow-wrap: anywhere; }',
        '.wf-status.wf-error { color: #B3261E; }',
        '.wf-status[hidden] { display: none; }',
        '.wf-busy { display: flex; align-items: center; gap: 10px; margin-top: 16px; font-size: 13px; color: rgba(11, 28, 24, 0.72); }',
        '.wf-busy[hidden] { display: none; }',
        '.wf-spinner { width: 18px; height: 18px; border-radius: 50%; border: 2px solid rgba(0, 106, 96, 0.25); border-top-color: #006A60; animation: wf-spin 0.9s linear infinite; }',
        '@keyframes wf-spin { to { transform: rotate(360deg); } }',
        '.wf-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 20px; flex-wrap: wrap; }',
        '.wf-actions[hidden] { display: none; }',
        '.wf-btn { appearance: none; border: 0; cursor: pointer; padding: 11px 20px; border-radius: 999px; font: inherit; font-size: 14px; font-weight: 600; }',
        '.wf-ghost { background: transparent; color: #006A60; }',
        '.wf-ghost:hover { background: rgba(0, 106, 96, 0.08); }',
        '.wf-primary { background: #006A60; color: #FFFFFF; }',
        '.wf-primary:hover { background: #00584F; }',
        '.wf-btn:disabled { opacity: 0.5; cursor: default; }',
        '</style>',
        '<div class="wf-backdrop" role="dialog" aria-modal="true" aria-labelledby="wf-title">',
        '<div class="wf-card">',
        '<div class="wf-kicker">Webify</div>',
        '<h2 class="wf-title" id="wf-title">Доступно обновление</h2>',
        '<p class="wf-sub" id="wf-sub"></p>',
        '<div class="wf-notes" id="wf-notes" hidden></div>',
        '<p class="wf-status" id="wf-status" hidden></p>',
        '<div class="wf-busy" id="wf-busy" hidden><span class="wf-spinner" aria-hidden="true"></span><span>Обновляем приложение…</span></div>',
        '<div class="wf-actions" id="wf-actions">',
        '<button type="button" class="wf-btn wf-ghost" id="wf-later">Позже</button>',
        '<button type="button" class="wf-btn wf-primary" id="wf-update">Обновить</button>',
        '</div>',
        '</div>',
        '</div>'
      ].join('');

      var sub = root.querySelector('#wf-sub');
      var notesEl = root.querySelector('#wf-notes');
      var statusEl = root.querySelector('#wf-status');
      var actionsEl = root.querySelector('#wf-actions');
      var busyEl = root.querySelector('#wf-busy');
      var laterBtn = root.querySelector('#wf-later');
      var updateBtn = root.querySelector('#wf-update');

      var versionName = String(DATA.versionName || '').trim();
      var subText = versionName
        ? 'Версия ' + versionName + ' (сборка ' + DATA.versionCode + ')'
        : 'Сборка ' + DATA.versionCode;
      if (DATA.appName) subText = DATA.appName + ' · ' + subText;
      if (sub) sub.textContent = subText;

      var notes = String(DATA.notes || '').trim();
      if (notes && notesEl) {
        notesEl.textContent = notes;
        notesEl.hidden = false;
      }

      function send(message) {
        try {
          if (window.ipc && typeof window.ipc.postMessage === 'function') {
            window.ipc.postMessage(message);
            return;
          }
        } catch (e) {}
        try {
          var img = new Image();
          var action = message === 'webify-update:install' ? 'install' : 'dismiss';
          img.src = 'app://localhost/__webify_update__/' + action + '?t=' + Date.now();
        } catch (e) {}
      }

      if (updateBtn) {
        updateBtn.addEventListener('click', function () {
          send('webify-update:install');
          updateBtn.disabled = true;
          if (laterBtn) laterBtn.disabled = true;
          if (actionsEl) actionsEl.hidden = true;
          if (busyEl) busyEl.hidden = false;
          if (statusEl) {
            statusEl.hidden = false;
            statusEl.className = 'wf-status';
            statusEl.textContent = 'Скачиваем обновление…';
          }
        });
      }
      if (laterBtn) {
        laterBtn.addEventListener('click', function () {
          send('webify-update:dismiss');
          window.__webifyUpdateOverlay = false;
          if (host.parentNode) host.parentNode.removeChild(host);
        });
      }

      window.__webifyUpdateStatus = function (kind, message) {
        if (!statusEl) return;
        statusEl.hidden = false;
        statusEl.className = 'wf-status' + (kind === 'error' ? ' wf-error' : '');
        statusEl.textContent = message || '';
        if (kind === 'error') {
          if (busyEl) busyEl.hidden = true;
          if (actionsEl) actionsEl.hidden = false;
          if (laterBtn) {
            laterBtn.disabled = false;
            laterBtn.textContent = 'Закрыть';
          }
          if (updateBtn) {
            updateBtn.disabled = false;
            updateBtn.textContent = 'Повторить';
          }
        }
      };

      (document.body || document.documentElement).appendChild(host);
      window.__webifyUpdateOverlay = true;
    } catch (err) {}
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  } else {
    start();
  }
})();"#;

    let mut script = String::with_capacity(head.len() + data.len() + tail.len() + 4);
    script.push_str(head);
    script.push_str(&data);
    script.push_str(tail);
    script
}

fn update_status_script(kind: &str, message: &str) -> String {
    let kind_json = serde_json::to_string(kind).unwrap_or_else(|_| "\"progress\"".to_string());
    let message_json = serde_json::to_string(message).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "if (typeof window.__webifyUpdateStatus === 'function') {{ window.__webifyUpdateStatus({kind_json}, {message_json}); }}"
    )
}

// ---------------------------------------------------------------------------
// Точка входа
// ---------------------------------------------------------------------------

fn main() {
    if let Err(message) = ensure_webview2() {
        fatal(&message);
    }

    let bundle = Bundle::load();
    let config = bundle.config.clone();

    let start_url = if config.is_url_mode() {
        config.start_url.clone()
    } else {
        format!("app://localhost/{}", encode_path_segments(&config.entry))
    };

    let site = Site {
        files: bundle.files,
        entry: config.entry.clone(),
    };

    let nav_policy = NavPolicy {
        url_mode: config.is_url_mode(),
        allowed_host: config.start_url_host(),
        open_external_in_browser: config.open_external_links_in_browser,
    };

    // Время жизни окна без сохранения его в структуре: tao 0.38 не требует
    // хранить Window, но он должен жить до конца event_loop.
    // Цикл типизирован: фоновые потоки обновления шлют сюда UserEvent
    // через EventLoopProxy.
    let mut event_loop_builder =
        tao::event_loop::EventLoopBuilder::<UserEvent>::with_user_event();
    let event_loop = event_loop_builder.build();
    let proxy = event_loop.create_proxy();

    let mut window_builder = tao::window::WindowBuilder::new()
        .with_title(&config.app_name)
        .with_inner_size(tao::dpi::LogicalSize::new(
            config.desktop.width as f64,
            config.desktop.height as f64,
        ))
        .with_min_inner_size(tao::dpi::LogicalSize::new(
            config.desktop.min_width as f64,
            config.desktop.min_height as f64,
        ))
        .with_resizable(config.desktop.resizable)
        .with_always_on_top(config.desktop.always_on_top);

    if config.fullscreen {
        window_builder =
            window_builder.with_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
    }

    if let Some(icon) = &bundle.icon {
        if let Ok(window_icon) =
            tao::window::Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height)
        {
            window_builder = window_builder.with_window_icon(Some(window_icon));
        }
    }

    let window = match window_builder.build(&event_loop) {
        Ok(w) => w,
        Err(err) => fatal(&format!("Не удалось создать окно: {err}")),
    };

    if config.desktop.center {
        if let Some(monitor) = window.primary_monitor() {
            let monitor_size = monitor.size();
            let monitor_pos = monitor.position();
            let window_size = window.outer_size();
            let x = monitor_pos.x
                + (monitor_size.width as i32 - window_size.width as i32).max(0) / 2;
            let y = monitor_pos.y
                + (monitor_size.height as i32 - window_size.height as i32).max(0) / 2;
            window.set_outer_position(tao::dpi::PhysicalPosition::new(x, y));
        }
    }

    // Слот с WebView нужен обработчику новых окон (target="_blank" /
    // window.open): внутренние ссылки открываем в том же WebView.
    let webview_slot: Rc<RefCell<Option<wry::WebView>>> = Rc::new(RefCell::new(None));

    let init_script = build_init_script(!config.allow_devtools, config.allow_zoom);

    let permissions = config.permissions.clone();
    let downloads_allowed = permissions.downloads;
    let allow_devtools = config.allow_devtools;
    let allow_zoom = config.allow_zoom;

    let nav_for_handler = nav_policy.clone();
    let nav_for_new_window = nav_policy.clone();
    let slot_for_new_window = Rc::clone(&webview_slot);
    let proxy_for_protocol = proxy.clone();
    let proxy_for_ipc = proxy.clone();

    let builder = wry::WebViewBuilder::new()
        .with_custom_protocol("app".to_string(), move |_webview_id, request| {
            match request.uri().path() {
                UPDATE_INSTALL_PATH => {
                    let _ = proxy_for_protocol.send_event(UserEvent::Install);
                    update_protocol_response()
                }
                UPDATE_DISMISS_PATH => {
                    let _ = proxy_for_protocol.send_event(UserEvent::Dismiss);
                    update_protocol_response()
                }
                path => serve_request(&site, path),
            }
        })
        .with_ipc_handler(move |request: wry::http::Request<String>| {
            match request.body().as_str() {
                "webify-update:install" => {
                    let _ = proxy_for_ipc.send_event(UserEvent::Install);
                }
                "webify-update:dismiss" => {
                    let _ = proxy_for_ipc.send_event(UserEvent::Dismiss);
                }
                _ => {}
            }
        })
        .with_navigation_handler(move |url: String| match nav_for_handler.decide(&url) {
            NavAction::InApp => true,
            NavAction::External => {
                open_external(&url);
                false
            }
            NavAction::Deny => false,
        })
        .with_new_window_req_handler(move |url: String, _features| {
            match nav_for_new_window.decide(&url) {
                NavAction::InApp => {
                    if let Some(webview) = slot_for_new_window.borrow().as_ref() {
                        let _ = webview.load_url(&url);
                    }
                }
                NavAction::External => open_external(&url),
                NavAction::Deny => {}
            }
            wry::NewWindowResponse::Deny
        })
        .with_permission_handler(move |kind: wry::PermissionKind| {
            use wry::{PermissionKind, PermissionResponse};
            let allowed = match kind {
                PermissionKind::Camera => permissions.camera,
                PermissionKind::Microphone => permissions.microphone,
                PermissionKind::Geolocation => permissions.geolocation,
                PermissionKind::Notifications => permissions.notifications,
                PermissionKind::ClipboardRead => permissions.clipboard,
                PermissionKind::AutomaticDownloads => permissions.downloads,
                // Аудио/видео автозапуск не является «опасным» разрешением,
                // но пусть тоже зависит от настроек — иначе поведение
                // различается между платформами.
                PermissionKind::Autoplay => true,
                _ => false,
            };
            if allowed {
                PermissionResponse::Allow
            } else {
                PermissionResponse::Deny
            }
        })
        .with_download_started_handler(move |_url, _path| downloads_allowed)
        .with_download_completed_handler(|url, path, success| {
            if success {
                if let Some(p) = path {
                    eprintln!("Webify: файл сохранён: {} ({url})", p.display());
                }
            } else {
                eprintln!("Webify: не удалось скачать {url}");
            }
        })
        .with_devtools(allow_devtools)
        .with_hotkeys_zoom(allow_zoom)
        .with_clipboard(true)
        .with_initialization_script(init_script);

    let webview = match build_webview(builder, &window, &start_url) {
        Ok(w) => w,
        Err(err) => fatal(&format!("Не удалось создать WebView: {err}")),
    };
    *webview_slot.borrow_mut() = Some(webview);

    // Если в app_config.json задан update.url, проверяем манифест в фоне.
    let update_url = config.update.url.clone();
    if !update_url.is_empty() {
        let proxy_for_check = proxy.clone();
        let current_version_code = config.version_code;
        let _ = std::thread::spawn(move || {
            match updater::check_for_update(&update_url, current_version_code) {
                Ok(Some(info)) => {
                    // Даём странице загрузиться, чтобы оверлей точно
                    // попал в её документ.
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    let _ = proxy_for_check.send_event(UserEvent::ShowUpdate(info));
                }
                Ok(None) => {}
                Err(err) => eprintln!("Webify: не удалось проверить обновления: {err}"),
            }
        });
    }

    let app_name = config.app_name.clone();
    let mut pending_update: Option<updater::UpdateInfo> = None;
    let mut installing = false;
    let proxy_for_loop = proxy.clone();

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = tao::event_loop::ControlFlow::Wait;
        match event {
            tao::event::Event::WindowEvent {
                event: tao::event::WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = tao::event_loop::ControlFlow::Exit;
            }
            tao::event::Event::UserEvent(user_event) => match user_event {
                UserEvent::ShowUpdate(info) => {
                    if installing || pending_update.is_some() {
                        return;
                    }
                    let js = overlay_script(&info, &app_name);
                    if let Some(webview) = webview_slot.borrow().as_ref() {
                        let _ = webview.evaluate_script(&js);
                    }
                    pending_update = Some(info);
                }
                UserEvent::Install => {
                    if installing {
                        return;
                    }
                    let Some(info) = pending_update.clone() else {
                        return;
                    };
                    installing = true;
                    let proxy_for_install = proxy_for_loop.clone();
                    let _ = std::thread::spawn(move || {
                        let status_proxy = proxy_for_install.clone();
                        let result =
                            updater::download_and_apply(&info, &mut |kind, message| {
                                let _ = status_proxy.send_event(UserEvent::Status {
                                    kind,
                                    message,
                                });
                            });
                        match result {
                            Ok(action) => {
                                let _ =
                                    proxy_for_install.send_event(UserEvent::Applied(action));
                            }
                            Err(message) => {
                                let _ = proxy_for_install.send_event(UserEvent::Status {
                                    kind: "error",
                                    message,
                                });
                                let _ = proxy_for_install.send_event(UserEvent::Failed);
                            }
                        }
                    });
                }
                UserEvent::Dismiss => {
                    if !installing {
                        pending_update = None;
                    }
                }
                UserEvent::Status { kind, message } => {
                    if let Some(webview) = webview_slot.borrow().as_ref() {
                        let js = update_status_script(kind, &message);
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::Failed => {
                    installing = false;
                }
                UserEvent::Applied(action) => match action {
                    updater::ApplyAction::Restart(path) => {
                        match std::process::Command::new(&path).spawn() {
                            Ok(_) => {
                                *control_flow = tao::event_loop::ControlFlow::Exit;
                            }
                            Err(err) => {
                                installing = false;
                                if let Some(webview) = webview_slot.borrow().as_ref() {
                                    let js = update_status_script(
                                        "error",
                                        &format!(
                                            "Обновление установлено, но не удалось перезапустить приложение: {err}"
                                        ),
                                    );
                                    let _ = webview.evaluate_script(&js);
                                }
                            }
                        }
                    }
                    updater::ApplyAction::Exit => {
                        *control_flow = tao::event_loop::ControlFlow::Exit;
                    }
                },
            },
            _ => {}
        }
    });
}

#[cfg(target_os = "linux")]
fn build_webview(
    builder: wry::WebViewBuilder<'_>,
    window: &tao::window::Window,
    start_url: &str,
) -> wry::Result<wry::WebView> {
    use tao::platform::unix::WindowExtUnix;
    use wry::WebViewBuilderExtUnix;

    // На Linux wry строит WebView внутри GTK-контейнера окна tao
    // (это единственный путь, работающий и в X11, и в Wayland).
    let vbox = window
        .default_vbox()
        .expect("tao window was built without a default vbox");
    builder.with_url(start_url).build_gtk(vbox)
}

#[cfg(not(target_os = "linux"))]
fn build_webview(
    builder: wry::WebViewBuilder<'_>,
    window: &tao::window::Window,
    start_url: &str,
) -> wry::Result<wry::WebView> {
    builder.with_url(start_url).build(window)
}

fn build_init_script(block_context_menu: bool, allow_zoom: bool) -> String {
    format!(
        r#"(function () {{
  var blockMenu = {block_menu};
  var allowZoom = {allow_zoom};
  try {{
    document.addEventListener('contextmenu', function (e) {{
      if (blockMenu && !(e.target && e.target.closest && e.target.closest('input, textarea, [contenteditable="true"]'))) {{
        e.preventDefault();
      }}
    }}, true);
    document.addEventListener('dragover', function (e) {{ e.preventDefault(); }}, false);
    document.addEventListener('drop', function (e) {{ e.preventDefault(); }}, false);
    if (!allowZoom) {{
      window.addEventListener('wheel', function (e) {{
        if (e.ctrlKey) {{ e.preventDefault(); }}
      }}, {{ passive: false }});
      document.addEventListener('touchstart', function (e) {{
        if (e.touches && e.touches.length > 1) {{ e.preventDefault(); }}
      }}, {{ passive: false }});
      document.addEventListener('gesturestart', function (e) {{ e.preventDefault(); }}, false);
    }}
  }} catch (_err) {{}}
}})();"#,
        block_menu = if block_context_menu { "true" } else { "false" },
        allow_zoom = if allow_zoom { "true" } else { "false" },
    )
}
