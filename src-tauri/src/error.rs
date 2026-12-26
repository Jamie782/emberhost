//! One serialisable error type shared by every backend module.
//! `code` is stable and machine readable; `message` is written for people.

use serde::Serialize;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid", message)
    }
    pub fn not_found(what: &str) -> Self {
        Self::new("not_found", format!("{what} was not found."))
    }
    pub fn cancelled() -> Self {
        Self::new("cancelled", "Cancelled.")
    }
    /// Prefix the message with what was being attempted.
    pub fn context(mut self, what: &str) -> Self {
        self.message = format!("{what}: {}", self.message);
        self
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind::*;
        let (code, message) = match e.kind() {
            NotFound => ("not_found", "The file or folder does not exist.".to_string()),
            PermissionDenied => (
                "permission",
                "Access was denied. The file may be open in another program or protected.".to_string(),
            ),
            AlreadyExists => ("exists", "Something with that name already exists.".to_string()),
            StorageFull => ("disk_full", "The disk is full.".to_string()),
            _ => ("io", e.to_string()),
        };
        Self::new(code, message)
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        let host = e.url().and_then(|u| u.host_str()).unwrap_or("the server").to_string();
        let message = if let Some(status) = e.status() {
            format!("{host} answered with an error ({status}).")
        } else if e.is_timeout() {
            format!("{host} took too long to answer.")
        } else if e.is_decode() {
            format!("{host} sent a reply EmberHost could not read.")
        } else {
            format!("Could not reach {host}. Check your internet connection.")
        };
        Self::new("network", message)
    }
}

macro_rules! from_display {
    ($($ty:ty => $code:literal),* $(,)?) => {
        $(impl From<$ty> for AppError {
            fn from(e: $ty) -> Self { Self::new($code, e.to_string()) }
        })*
    };
}

from_display! {
    rusqlite::Error => "database",
    serde_json::Error => "json",
    zip::result::ZipError => "archive",
    tokio::task::JoinError => "internal",
    walkdir::Error => "io",
    uuid::Error => "invalid",
    keyring::Error => "credentials",
}
