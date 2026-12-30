//! **Webify core** — ядро кроссплатформенной утилиты Webify.
//!
//! Превращает ссылку на сайт, одиночный HTML-файл или ZIP-экспорт
//! Google AI Studio в нативные приложения:
//!
//! * **Android** — пересборка готового APK-шаблона (AXML, `resources.arsc`,
//!   PNG-иконки) и подпись APK Signature Scheme v2;
//! * **Windows** — патч PE-ресурсов (иконки) + ZIP-оверлей в конце EXE;
//! * **Linux** — ZIP-оверлей в конце ELF-раннера;
//! * **macOS** — сборка `.app`-бандла (`Info.plist`, `icon.icns`, оверлей).
//!
//! Ядро собирается как `cdylib` + `rlib` и экспортирует API для Kotlin
//! через UniFFI (см. [`ffi`]).

uniffi::setup_scaffolding!();

pub mod arsc;
pub mod axml;
pub mod builder;
pub mod config;
pub mod error;
pub mod ffi;
pub mod icon;
pub mod node_runtime;
pub mod offline_bundle;
pub mod overlay;
pub mod pe;
pub mod plugins;
pub mod pool;
pub mod projects;
pub mod signing;
pub mod source;
pub mod templates;
pub mod types;
pub mod update;

pub use builder::build_with_progress;
pub use config::AppConfig;
pub use error::{Result, WebifyError};
pub use plugins::PluginInfo;
pub use projects::SavedProject;
pub use templates::TemplateStatus;
pub use types::{BuildArtifact, BuildMode, BuildReport, BuildRequest, Platform, SourceKind};
