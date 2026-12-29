//! Конфигурация приложения (`app_config.json`) и утилиты для имён и цветов.
//!
//! Схема одна для всех платформ:
//!   * `webify-core` пишет её в оверлей/APK;
//!   * Android-шаблон читает из `assets/app_config.json`;
//!   * desktop-runner читает из ZIP-оверлея.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const DEFAULT_THEME_COLOR: &str = "#006A60";
pub const DEFAULT_BACKGROUND_COLOR: &str = "#F4FBF7";
pub const DEFAULT_STATUS_BAR_COLOR: &str = "#006A60";
pub const DEFAULT_NAVIGATION_BAR_COLOR: &str = "#00382F";
pub const DEFAULT_APP_NAME: &str = "Webify App";
pub const DEFAULT_PACKAGE_ID: &str = "org.webify.app";
pub const DEFAULT_VERSION_NAME: &str = "1.0.0";

/// Длина случайного суффикса package id (`[a-z][a-z2-9]{5}`).
pub const PACKAGE_ID_SUFFIX_LEN: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PermissionsConfig {
    pub camera: bool,
    pub microphone: bool,
    pub geolocation: bool,
    pub notifications: bool,
    pub clipboard: bool,
    pub downloads: bool,
}

impl Default for PermissionsConfig {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AndroidConfig {
    /// `auto` | `portrait` | `landscape` | `sensor`.
    pub orientation: String,
}

impl Default for AndroidConfig {
    fn default() -> Self {
        Self {
            orientation: "auto".to_string(),
        }
    }
}

/// Настройки обновлений собранного приложения.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateConfig {
    /// Ссылка на JSON-манифест обновлений (`webify-update.json`).
    /// Пустая строка — проверка обновлений выключена.
    pub url: String,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self { url: String::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    pub width: u32,
    pub height: u32,
    pub min_width: u32,
    pub min_height: u32,
    pub resizable: bool,
    pub center: bool,
    pub always_on_top: bool,
}

impl Default for DesktopConfig {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema_version: u32,
    pub app_name: String,
    pub package_id: String,
    pub version_name: String,
    pub version_code: u32,
    /// `url` | `html` | `zip` | `folder`.
    pub source_kind: String,
    /// `url` | `local`.
    pub launch_mode: String,
    pub start_url: String,
    pub entry: String,
    pub theme_color: String,
    pub background_color: String,
    pub status_bar_color: String,
    pub navigation_bar_color: String,
    pub fullscreen: bool,
    pub allow_zoom: bool,
    pub pull_to_refresh: bool,
    pub allow_devtools: bool,
    pub open_external_links_in_browser: bool,
    pub pin_code: String,
    pub permissions: PermissionsConfig,
    pub android: AndroidConfig,
    pub desktop: DesktopConfig,
    pub update: UpdateConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            app_name: DEFAULT_APP_NAME.to_string(),
            package_id: DEFAULT_PACKAGE_ID.to_string(),
            version_name: DEFAULT_VERSION_NAME.to_string(),
            version_code: 1,
            source_kind: "folder".to_string(),
            launch_mode: "local".to_string(),
            start_url: String::new(),
            entry: "index.html".to_string(),
            theme_color: DEFAULT_THEME_COLOR.to_string(),
            background_color: DEFAULT_BACKGROUND_COLOR.to_string(),
            status_bar_color: DEFAULT_STATUS_BAR_COLOR.to_string(),
            navigation_bar_color: DEFAULT_NAVIGATION_BAR_COLOR.to_string(),
            fullscreen: false,
            allow_zoom: false,
            pull_to_refresh: true,
            allow_devtools: false,
            open_external_links_in_browser: true,
            pin_code: String::new(),
            permissions: PermissionsConfig::default(),
            android: AndroidConfig::default(),
            desktop: DesktopConfig::default(),
            update: UpdateConfig::default(),
        }
    }
}

impl AppConfig {
    /// Приводит поля к безопасным значениям (идемпотентно).
    pub fn normalize(&mut self) {
        self.schema_version = 1;

        let name = self.app_name.trim();
        self.app_name = if name.is_empty() {
            DEFAULT_APP_NAME.to_string()
        } else {
            name.to_string()
        };

        // Валидный package id, заданный пользователем (или сохранённый в
        // проекте), не трогаем. Пустой или битый — генерируем уникальный
        // с коротким случайным суффиксом, чтобы два разных приложения с
        // одинаковым именем не конфликтовали при установке.
        let raw_package = self.package_id.trim().to_ascii_lowercase();
        self.package_id = if is_valid_package_id(&raw_package) {
            raw_package
        } else {
            generate_package_id(&self.app_name)
        };

        let version_name = self.version_name.trim();
        self.version_name = if version_name.is_empty() {
            DEFAULT_VERSION_NAME.to_string()
        } else {
            version_name.to_string()
        };
        if self.version_code == 0 {
            self.version_code = 1;
        }

        self.entry = sanitize_entry(&self.entry);

        if self.launch_mode != "url" {
            self.launch_mode = "local".to_string();
        }
        let start = self.start_url.trim().to_string();
        self.start_url = if self.launch_mode == "url" {
            normalize_url(&start).unwrap_or_default()
        } else {
            String::new()
        };
        if self.launch_mode == "url" && self.start_url.is_empty() {
            self.launch_mode = "local".to_string();
        }
        if self.launch_mode == "local" {
            self.start_url.clear();
        }

        self.theme_color = normalize_hex_color(&self.theme_color, DEFAULT_THEME_COLOR);
        self.background_color = normalize_hex_color(&self.background_color, DEFAULT_BACKGROUND_COLOR);
        self.status_bar_color = normalize_hex_color(&self.status_bar_color, &self.theme_color.clone());
        if self.status_bar_color == DEFAULT_STATUS_BAR_COLOR && self.theme_color != DEFAULT_THEME_COLOR {
            // Если пользователь не задал отдельный цвет статус-бара —
            // используем цвет темы.
            self.status_bar_color = self.theme_color.clone();
        }
        let nav_fallback = darken_color(&self.theme_color, 0.55);
        self.navigation_bar_color = normalize_hex_color(&self.navigation_bar_color, &nav_fallback);

        self.pin_code = sanitize_pin(&self.pin_code);

        self.android.orientation = match self.android.orientation.trim().to_ascii_lowercase().as_str() {
            "portrait" => "portrait",
            "landscape" => "landscape",
            "sensor" => "sensor",
            _ => "auto",
        }
        .to_string();

        let mut desktop = std::mem::take(&mut self.desktop);
        desktop.width = desktop.width.clamp(360, 7680);
        desktop.height = desktop.height.clamp(320, 4320);
        desktop.min_width = desktop.min_width.clamp(200, desktop.width);
        desktop.min_height = desktop.min_height.clamp(160, desktop.height);
        self.desktop = desktop;

        // Пустая или некорректная ссылка на манифест обновлений
        // означает, что проверка обновлений выключена.
        let update_raw = self.update.url.trim();
        self.update.url = if update_raw.is_empty() {
            String::new()
        } else {
            normalize_url(update_raw).unwrap_or_default()
        };
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn is_url_mode(&self) -> bool {
        self.launch_mode == "url" && !self.start_url.is_empty()
    }
}

// ---------------------------------------------------------------------------
// URL
// ---------------------------------------------------------------------------

/// Нормализует пользовательскую ссылку: добавляет `https://`, если схемы нет.
pub fn normalize_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if let Some(rest) = trimmed.strip_prefix("//") {
        format!("https://{rest}")
    } else if has_url_scheme(trimmed) {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = url::Url::parse(&with_scheme).ok()?;
    match parsed.scheme() {
        "http" | "https" => {
            if parsed.host_str().map(|h| !h.is_empty()).unwrap_or(false) {
                Some(parsed.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn has_url_scheme(s: &str) -> bool {
    // Схема: буква, затем буквы/цифры/+/-/. до первого ':'.
    let Some(colon) = s.find(':') else {
        return false;
    };
    let scheme = &s[..colon];
    let mut chars = scheme.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
}

// ---------------------------------------------------------------------------
// Цвета
// ---------------------------------------------------------------------------

/// Принимает `#rgb`, `#rrggbb` (или без `#`) и возвращает `#RRGGBB`.
pub fn normalize_hex_color(input: &str, fallback: &str) -> String {
    parse_hex_color(input)
        .map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))
        .unwrap_or_else(|| normalize_hex_color_inner_fallback(fallback))
}

fn normalize_hex_color_inner_fallback(fallback: &str) -> String {
    let f = fallback.trim().trim_start_matches('#');
    let rgb = parse_hex_digits(f).unwrap_or([0x00, 0x6A, 0x60]);
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub fn parse_hex_color(input: &str) -> Option<[u8; 3]> {
    let s = input.trim().trim_start_matches('#');
    parse_hex_digits(s)
}

fn parse_hex_digits(s: &str) -> Option<[u8; 3]> {
    if s.len() == 3 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = [0u8; 3];
        for (i, ch) in s.chars().enumerate() {
            let v = ch.to_digit(16)? as u8;
            out[i] = v * 17;
        }
        return Some(out);
    }
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        return Some([r, g, b]);
    }
    // #RRGGBBAA — альфа игнорируется (используем RGB).
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        return Some([r, g, b]);
    }
    None
}

/// Затемняет цвет: `factor` в диапазоне 0.0..=1.0 (0.5 — вдвое темнее).
pub fn darken_color(hex: &str, factor: f32) -> String {
    let [r, g, b] = parse_hex_color(hex).unwrap_or([0x00, 0x6A, 0x60]);
    let f = factor.clamp(0.0, 1.0);
    let r = (r as f32 * f).round() as u8;
    let g = (g as f32 * f).round() as u8;
    let b = (b as f32 * f).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

// ---------------------------------------------------------------------------
// Имена, slug'и, package id
// ---------------------------------------------------------------------------

/// Транслитерация кириллицы в латиницу (для имён файлов и package id).
pub fn transliterate(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let lower = ch.to_ascii_lowercase();
        let mapped = match ch.to_lowercase().next().unwrap_or(ch) {
            'а' => Some("a"),
            'б' => Some("b"),
            'в' => Some("v"),
            'г' => Some("g"),
            'д' => Some("d"),
            'е' => Some("e"),
            'ё' => Some("e"),
            'ж' => Some("zh"),
            'з' => Some("z"),
            'и' => Some("i"),
            'й' => Some("y"),
            'к' => Some("k"),
            'л' => Some("l"),
            'м' => Some("m"),
            'н' => Some("n"),
            'о' => Some("o"),
            'п' => Some("p"),
            'р' => Some("r"),
            'с' => Some("s"),
            'т' => Some("t"),
            'у' => Some("u"),
            'ф' => Some("f"),
            'х' => Some("kh"),
            'ц' => Some("ts"),
            'ч' => Some("ch"),
            'ш' => Some("sh"),
            'щ' => Some("shch"),
            'ъ' | 'ь' => Some(""),
            'ы' => Some("y"),
            'э' => Some("e"),
            'ю' => Some("yu"),
            'я' => Some("ya"),
            'і' => Some("i"),
            'ї' => Some("yi"),
            'є' => Some("ye"),
            'ґ' => Some("g"),
            _ => None,
        };
        if let Some(ascii) = mapped {
            if ch.is_uppercase() {
                let mut chars = ascii.chars();
                if let Some(first) = chars.next() {
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                }
            } else {
                out.push_str(ascii);
            }
        } else if lower == ch {
            out.push(ch);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Безопасное ASCII-имя для файла: `[A-Za-z0-9._-]`, пробелы → `-`.
pub fn slug_ascii(input: &str) -> String {
    let latin = transliterate(input);
    let mut out = String::with_capacity(latin.len());
    let mut last_dash = false;
    for ch in latin.chars() {
        let mapped = if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
            Some(ch)
        } else if ch.is_whitespace() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            Some('-')
        } else {
            None
        };
        if let Some(c) = mapped {
            if c == '-' || c == '.' || c == '_' {
                if last_dash {
                    continue;
                }
                last_dash = true;
            } else {
                last_dash = false;
            }
            out.push(c);
        }
    }
    let trimmed = out.trim_matches(|c| c == '-' || c == '.' || c == '_' || c == ' ');
    let mut result: String = trimmed.chars().take(64).collect();
    result = result.trim_end_matches(['-', '.', '_']).to_string();
    if result.is_empty() {
        "WebifyApp".to_string()
    } else {
        result
    }
}

/// Проверка Android/Java package id: минимум 2 сегмента, lowercase,
/// каждый сегмент начинается с латинской буквы.
pub fn is_valid_package_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 2 || parts.len() > 8 {
        return false;
    }
    parts.iter().all(|seg| {
        if seg.is_empty() || seg.len() > 40 {
            return false;
        }
        let mut chars = seg.chars();
        match chars.next() {
            Some(c) if c.is_ascii_lowercase() => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    })
}

/// Случайные байты из системного CSPRNG (`getrandom`). Если источник
/// недоступен (почти не бывает), подмешиваем время и pid, чтобы не паниковать.
pub(crate) fn random_bytes(len: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; len];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut state = (nanos as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9e37_79b9_7f4a_7c15;
        for byte in bytes.iter_mut() {
            // xorshift64* — только как аварийный запасной вариант.
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            *byte = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u8;
        }
    }
    bytes
}

/// Случайный суффикс для package id: первая буква `a-z` (сегмент Android
/// package id обязан начинаться с буквы), остальные — `a-z` или `2-9`
/// (без `0` и `1`, чтобы не путать их с буквами `o`/`l`).
/// Всего `PACKAGE_ID_SUFFIX_LEN` символов, например `k3f9q2`.
pub fn random_package_suffix() -> String {
    const ALPHABET: &[u8; 34] = b"abcdefghijklmnopqrstuvwxyz23456789";
    let bytes = random_bytes(PACKAGE_ID_SUFFIX_LEN);
    let mut out = String::with_capacity(PACKAGE_ID_SUFFIX_LEN);
    // Первый символ — только буква.
    let first = b'a' + (bytes[0] % 26);
    out.push(first as char);
    for byte in bytes.iter().skip(1).take(PACKAGE_ID_SUFFIX_LEN.saturating_sub(1)) {
        out.push(ALPHABET[(byte % ALPHABET.len() as u8) as usize] as char);
    }
    out
}

/// Уникальный package id по умолчанию: `org.<slug>.<суффикс>`.
/// Например, для приложения «Name Example» — `org.nameexample.k3f9q2`.
/// Суффикс случаен, поэтому два новых проекта с одинаковым названием
/// получают разные package id и, как следствие, разные ключи подписи.
pub fn generate_package_id(app_name: &str) -> String {
    format!("{}.{}", sanitize_package_id("", app_name), random_package_suffix())
}

/// Возвращает корректный package id: переданный, если он валиден, иначе
/// новый уникальный `org.<slug>.<суффикс>`.
///
/// Используется при нормализации конфига и при сборке: пустой `package_id`
/// в запросе больше не превращается в общий детерминированный идентификатор.
/// Явно заданный (и сохранённый в проекте) id не меняется — это сохраняет
/// установку обновлений поверх старой версии.
pub fn resolve_package_id(raw: &str, app_name: &str) -> String {
    let candidate: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
        .flat_map(|c| c.to_lowercase())
        .collect();
    let candidate = candidate.trim_matches('.').to_string();
    if is_valid_package_id(&candidate) {
        candidate
    } else {
        generate_package_id(app_name)
    }
}

/// Возвращает корректный package id: переданный (нормализованный) или
/// производный от имени приложения `org.<slug>` (без суффикса).
/// Для новых проектов используйте [`generate_package_id`] или
/// [`resolve_package_id`], чтобы избежать коллизий.
pub fn sanitize_package_id(raw: &str, app_name: &str) -> String {
    let candidate: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
        .flat_map(|c| c.to_lowercase())
        .collect();
    let candidate = candidate.trim_matches('.').to_string();
    if is_valid_package_id(&candidate) {
        return candidate;
    }

    let latin = transliterate(app_name).to_ascii_lowercase();
    let mut ident: String = latin.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if ident.is_empty() {
        ident = "app".to_string();
    }
    if ident.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        ident = format!("app{ident}");
    }
    ident.truncate(32);
    format!("org.{ident}")
}

/// Ограничивает `version_name` допустимыми для Android/macOS символами.
pub fn sanitize_version_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        .collect();
    if cleaned.is_empty() {
        DEFAULT_VERSION_NAME.to_string()
    } else {
        cleaned.chars().take(48).collect()
    }
}

/// Нормализует путь точки входа внутри `www/`.
pub fn sanitize_entry(raw: &str) -> String {
    let replaced = raw.trim().replace('\\', "/");
    let trimmed = replaced.trim_start_matches('/');
    if trimmed.is_empty() {
        return "index.html".to_string();
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return "index.html".to_string();
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        "index.html".to_string()
    } else {
        parts.join("/")
    }
}

/// PIN-код: только цифры, 4–10 знаков; иначе пустая строка (PIN отключён).
pub fn sanitize_pin(raw: &str) -> String {
    let digits: String = raw.trim().chars().filter(|c| c.is_ascii_digit()).collect();
    if (4..=10).contains(&digits.len()) {
        digits
    } else {
        String::new()
    }
}

/// HTML-экранирование (для имён и URL в генерируемых страницах).
pub fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// XML-экранирование (для Info.plist и т.п.).
pub fn xml_escape(input: &str) -> String {
    html_escape(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(normalize_hex_color("#abc", "#000000"), "#AABBCC");
        assert_eq!(normalize_hex_color("006a60", "#000000"), "#006A60");
        assert_eq!(normalize_hex_color("oops", "#006A60"), "#006A60");
        assert_eq!(darken_color("#006A60", 0.5), "#003530");
    }

    #[test]
    fn slugs_and_ids() {
        assert_eq!(slug_ascii("Мои Заметки 2.0"), "Moi-Zametki-2.0");
        assert_eq!(slug_ascii("   "), "WebifyApp");
        assert!(is_valid_package_id("com.example.app"));
        assert!(!is_valid_package_id("single"));
        assert_eq!(
            sanitize_package_id("", "Моё приложение"),
            "org.moeprilozhenie"
        );
        assert_eq!(sanitize_package_id("Com.Example.App", "X"), "com.example.app");
    }

    #[test]
    fn generated_package_ids_are_unique_and_valid() {
        let a = generate_package_id("Моё приложение");
        let b = generate_package_id("Моё приложение");
        assert_ne!(a, b, "два новых проекта не должны получать одинаковый package id");
        assert!(a.starts_with("org.moeprilozhenie."));
        assert!(!a.starts_with("org.webify."));
        assert!(is_valid_package_id(&a), "невалидный package id: {a}");
        assert!(is_valid_package_id(&b), "невалидный package id: {b}");

        let suffix_a = a.rsplit('.').next().unwrap();
        let suffix_b = b.rsplit('.').next().unwrap();
        assert_eq!(suffix_a.len(), PACKAGE_ID_SUFFIX_LEN);
        assert_eq!(suffix_b.len(), PACKAGE_ID_SUFFIX_LEN);
        assert!(suffix_a.chars().next().unwrap().is_ascii_lowercase());
        assert!(suffix_a
            .chars()
            .all(|c| c.is_ascii_lowercase() || ('2'..='9').contains(&c)));

        // Формат из задачи: org.<транслит названия>.<6 случайных символов>.
        let named = generate_package_id("Name Example");
        assert!(named.starts_with("org.nameexample."), "{named}");
        let suffix = named.rsplit('.').next().unwrap();
        assert_eq!(suffix.len(), PACKAGE_ID_SUFFIX_LEN);
        assert!(suffix.as_bytes()[0].is_ascii_lowercase());
        assert!(suffix
            .chars()
            .all(|c| c.is_ascii_lowercase() || ('2'..='9').contains(&c)));
        assert!(!suffix.contains(['0', '1']));
    }

    #[test]
    fn resolve_keeps_explicit_package_id_and_replaces_empty() {
        assert_eq!(resolve_package_id("org.webify.demo", "Демо"), "org.webify.demo");
        let generated = resolve_package_id("", "Демо");
        assert!(generated.starts_with("org.demo."));
        assert!(is_valid_package_id(&generated));
        assert_ne!(generated, "org.demo");

        // Битый package id тоже заменяется на уникальный.
        let fixed = resolve_package_id("not a package", "Демо");
        assert!(is_valid_package_id(&fixed));
        assert!(fixed.starts_with("org.demo."));
    }

    #[test]
    fn config_normalize_assigns_and_preserves_unique_package_id() {
        let mut config = AppConfig::default();
        config.package_id.clear();
        config.app_name = "Моё приложение".into();
        config.normalize();
        assert!(config.package_id.starts_with("org.moeprilozhenie."));
        assert!(is_valid_package_id(&config.package_id));
        let assigned = config.package_id.clone();

        // Повторная нормализация идемпотентна — package id не меняется.
        config.normalize();
        assert_eq!(config.package_id, assigned);

        // Явно заданный валидный package id сохраняется как есть.
        let mut explicit = AppConfig::default();
        explicit.package_id = "com.example.myapp".into();
        explicit.normalize();
        assert_eq!(explicit.package_id, "com.example.myapp");
    }

    #[test]
    fn urls() {
        assert_eq!(normalize_url("example.com").as_deref(), Some("https://example.com/"));
        assert_eq!(normalize_url("http://a.b/x").as_deref(), Some("http://a.b/x"));
        assert!(normalize_url("javascript:alert(1)").is_none());
        assert!(normalize_url("").is_none());
    }

    #[test]
    fn update_url_is_normalized() {
        let mut config = AppConfig::default();
        assert_eq!(config.update.url, "");
        config.update.url = "example.com/webify-update.json".into();
        config.normalize();
        assert_eq!(
            config.update.url,
            "https://example.com/webify-update.json"
        );

        config.update.url = "javascript:alert(1)".into();
        config.normalize();
        assert_eq!(config.update.url, "");
    }
}
