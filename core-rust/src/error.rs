//! Ошибки `webify-core` (экспортируются в Kotlin через UniFFI как flat error).

use std::fmt;

/// Единый тип ошибок для Rust API и UniFFI.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum WebifyError {
    #[error("Некорректные параметры: {0}")]
    InvalidInput(String),
    #[error("Ошибка исходников: {0}")]
    Source(String),
    #[error("Ошибка шаблона: {0}")]
    Template(String),
    #[error("Ошибка сборки: {0}")]
    Build(String),
    #[error("Ошибка ввода-вывода: {0}")]
    Io(String),
}

impl WebifyError {
    /// Короткий машиночитаемый код для логов и диагностики.
    pub fn code(&self) -> &'static str {
        match self {
            WebifyError::InvalidInput(_) => "invalid_input",
            WebifyError::Source(_) => "source",
            WebifyError::Template(_) => "template",
            WebifyError::Build(_) => "build",
            WebifyError::Io(_) => "io",
        }
    }

    pub fn invalid(message: impl fmt::Display) -> Self {
        WebifyError::InvalidInput(message.to_string())
    }

    pub fn source(message: impl fmt::Display) -> Self {
        WebifyError::Source(message.to_string())
    }

    pub fn template(message: impl fmt::Display) -> Self {
        WebifyError::Template(message.to_string())
    }

    pub fn build(message: impl fmt::Display) -> Self {
        WebifyError::Build(message.to_string())
    }
}

impl From<std::io::Error> for WebifyError {
    fn from(err: std::io::Error) -> Self {
        WebifyError::Io(err.to_string())
    }
}

impl From<zip::result::ZipError> for WebifyError {
    fn from(err: zip::result::ZipError) -> Self {
        WebifyError::Build(format!("ZIP: {err}"))
    }
}

impl From<serde_json::Error> for WebifyError {
    fn from(err: serde_json::Error) -> Self {
        WebifyError::Build(format!("JSON: {err}"))
    }
}

impl From<image::ImageError> for WebifyError {
    fn from(err: image::ImageError) -> Self {
        WebifyError::InvalidInput(format!("Не удалось обработать изображение: {err}"))
    }
}

pub type Result<T> = std::result::Result<T, WebifyError>;
