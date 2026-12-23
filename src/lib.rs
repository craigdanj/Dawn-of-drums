#![forbid(unsafe_code)]
#[cfg(feature = "desktop")]
pub mod audio;
pub mod content;
pub mod engine;
pub mod export;
pub mod model;
pub mod plugin;
pub mod songs;
#[cfg(feature = "desktop")]
pub mod ui;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, BoxError>;
