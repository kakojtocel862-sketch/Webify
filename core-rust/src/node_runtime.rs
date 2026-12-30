//! Мобильная среда Node.js (Android): нативная программа-лаунчер из
//! `libwebify_node.so`, JS-ассеты npm и драйвер сборки Vite.
//!
//! Android-приложение один раз при старте вызывает
//! [`configure_node_runtime`] (через UniFFI) и передаёт пути к:
//! * нативному исполняемому файлу Node.js Mobile (`node_bin`);
//! * `npm-cli.js` (`npm_cli`);
//! * JS-драйверу сборки Vite (`build_driver`);
//! * Intl-полифиллу, подключаемому через `NODE_OPTIONS` (`intl_shim`);
//! * бинарю esbuild для текущего ABI (`esbuild_bin`).
//!
//! Для отладки и тестов те же значения можно задать переменными окружения
//! `WEBIFY_NODE`, `WEBIFY_NPM_CLI`, `WEBIFY_BUILD_DRIVER`,
//! `WEBIFY_INTL_SHIM`, `WEBIFY_ESBUILD_BIN`.

use std::sync::{Mutex, OnceLock};

/// Пути мобильной среды Node.js. Все поля — абсолютные пути к файлам.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobileNodeRuntime {
    pub node_bin: String,
    pub npm_cli: String,
    pub build_driver: String,
    pub intl_shim: String,
    pub esbuild_bin: String,
}

static CONFIGURED: OnceLock<Mutex<Option<MobileNodeRuntime>>> = OnceLock::new();

fn storage() -> &'static Mutex<Option<MobileNodeRuntime>> {
    CONFIGURED.get_or_init(|| Mutex::new(None))
}

/// Настраивает мобильную среду Node.js. Вызывается из Kotlin перед сборкой
/// исходного проекта Google AI Studio. Повторный вызов заменяет конфигурацию.
pub fn configure(
    node_bin: String,
    npm_cli: String,
    build_driver: String,
    intl_shim: String,
    esbuild_bin: String,
) -> Result<(), String> {
    let cfg = MobileNodeRuntime {
        node_bin: node_bin.trim().to_string(),
        npm_cli: npm_cli.trim().to_string(),
        build_driver: build_driver.trim().to_string(),
        intl_shim: intl_shim.trim().to_string(),
        esbuild_bin: esbuild_bin.trim().to_string(),
    };
    if cfg.node_bin.is_empty() {
        return Err("не указан путь к исполняемому файлу Node.js".to_string());
    }
    if cfg.npm_cli.is_empty() {
        return Err("не указан путь к npm-cli.js".to_string());
    }
    if cfg.build_driver.is_empty() {
        return Err("не указан путь к драйверу сборки Vite".to_string());
    }
    let mut guard = storage()
        .lock()
        .map_err(|_| "не удалось сохранить настройки Node.js".to_string())?;
    *guard = Some(cfg);
    Ok(())
}

fn env_value(name: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .unwrap_or_default()
}

/// Возвращает настроенную мобильную среду Node.js или `None`, если она не
/// сконфигурирована (тогда используется обычный npm из PATH / `WEBIFY_NPM`).
pub fn mobile_runtime() -> Option<MobileNodeRuntime> {
    if let Ok(guard) = storage().lock() {
        if let Some(cfg) = guard.as_ref() {
            return Some(cfg.clone());
        }
    }
    let node_bin = env_value("WEBIFY_NODE");
    let npm_cli = env_value("WEBIFY_NPM_CLI");
    if node_bin.is_empty() || npm_cli.is_empty() {
        return None;
    }
    let build_driver = env_value("WEBIFY_BUILD_DRIVER");
    if build_driver.is_empty() {
        return None;
    }
    Some(MobileNodeRuntime {
        node_bin,
        npm_cli,
        build_driver,
        intl_shim: env_value("WEBIFY_INTL_SHIM"),
        esbuild_bin: env_value("WEBIFY_ESBUILD_BIN"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_configuration() {
        assert!(configure(String::new(), "npm.js".into(), "driver.js".into(), String::new(), String::new()).is_err());
        assert!(configure("node".into(), String::new(), "driver.js".into(), String::new(), String::new()).is_err());
        assert!(configure("node".into(), "npm.js".into(), String::new(), String::new(), String::new()).is_err());
    }
}
