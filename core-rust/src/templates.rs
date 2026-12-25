//! Встроенные шаблоны раннеров, которые CI кладёт в `core-rust/templates/`
//! перед сборкой (см. `core-rust/build.rs`).
//!
//! Если шаблон не был положен (локальная сборка без CI), `build.rs`
//! подставляет строку-заглушку `WEBIFY_TEMPLATE_PLACEHOLDER:<имя>`, а
//! функции этого модуля возвращают понятную ошибку `Template`.

use serde::{Deserialize, Serialize};

use crate::error::{Result, WebifyError};

pub const TEMPLATE_BASE_APK: &str = "base_template.apk";
pub const TEMPLATE_RUNNER_WINDOWS: &str = "runner-win.exe";
pub const TEMPLATE_RUNNER_LINUX: &str = "runner-linux";
pub const TEMPLATE_RUNNER_MACOS: &str = "runner-macos";

const PLACEHOLDER_PREFIX: &str = "WEBIFY_TEMPLATE_PLACEHOLDER:";

/// Неподписанный APK Android-раннера (без `assets/www` и конфига).
pub const BASE_TEMPLATE_APK: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/templates/base_template.apk"));
/// Windows-раннер (tao + wry/WebView2).
pub const RUNNER_WINDOWS: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/templates/runner-win.exe"));
/// Linux-раннер (tao + wry/WebKitGTK 4.1, x86_64).
pub const RUNNER_LINUX: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/templates/runner-linux"));
/// macOS-раннер (tao + wry/WKWebView, universal).
pub const RUNNER_MACOS: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/templates/runner-macos"));

/// Правда ли вместо файла шаблона лежит заглушка от `build.rs`.
pub fn is_placeholder(bytes: &[u8]) -> bool {
    bytes.starts_with(PLACEHOLDER_PREFIX.as_bytes())
}

/// Какие шаблоны встроены в текущую сборку ядра.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TemplateStatus {
    pub android: bool,
    pub windows: bool,
    pub linux: bool,
    pub macos: bool,
}

impl TemplateStatus {
    pub fn is_complete(&self) -> bool {
        self.android && self.windows && self.linux && self.macos
    }

    /// Имена отсутствующих шаблонов (для сообщений об ошибке).
    pub fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if !self.android {
            missing.push(TEMPLATE_BASE_APK);
        }
        if !self.windows {
            missing.push(TEMPLATE_RUNNER_WINDOWS);
        }
        if !self.linux {
            missing.push(TEMPLATE_RUNNER_LINUX);
        }
        if !self.macos {
            missing.push(TEMPLATE_RUNNER_MACOS);
        }
        missing
    }
}

/// Статус встроенных шаблонов.
pub fn templates_status() -> TemplateStatus {
    TemplateStatus {
        android: !is_placeholder(BASE_TEMPLATE_APK),
        windows: !is_placeholder(RUNNER_WINDOWS),
        linux: !is_placeholder(RUNNER_LINUX),
        macos: !is_placeholder(RUNNER_MACOS),
    }
}

/// Возвращает шаблон или ошибку `Template`, если он не встроен.
fn require(name: &str, bytes: &'static [u8]) -> Result<&'static [u8]> {
    if is_placeholder(bytes) || bytes.is_empty() {
        return Err(WebifyError::template(format!(
            "Шаблон «{name}» не встроен в webify-core. Соберите шаблоны (см. .github/workflows/build.yml) \
             и пересоберите ядро."
        )));
    }
    Ok(bytes)
}

/// Неподписанный APK-шаблон Android-раннера.
pub fn base_template_apk() -> Result<&'static [u8]> {
    require(TEMPLATE_BASE_APK, BASE_TEMPLATE_APK)
}

/// Windows-раннер (PE EXE с ресурсами-иконками).
pub fn runner_windows() -> Result<&'static [u8]> {
    require(TEMPLATE_RUNNER_WINDOWS, RUNNER_WINDOWS)
}

/// Linux-раннер (ELF x86_64).
pub fn runner_linux() -> Result<&'static [u8]> {
    require(TEMPLATE_RUNNER_LINUX, RUNNER_LINUX)
}

/// macOS-раннер (Mach-O universal).
pub fn runner_macos() -> Result<&'static [u8]> {
    require(TEMPLATE_RUNNER_MACOS, RUNNER_MACOS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_detection() {
        assert!(is_placeholder(b"WEBIFY_TEMPLATE_PLACEHOLDER:runner-linux"));
        assert!(!is_placeholder(b"PK\x03\x04"));
        // В тестовой среде без CI шаблоны — заглушки; функции должны
        // возвращать ошибку `Template`, а не паниковать.
        let status = templates_status();
        if !status.android {
            assert!(matches!(base_template_apk(), Err(WebifyError::Template(_))));
        }
        if !status.is_complete() {
            assert!(!status.missing().is_empty());
        }
    }
}
