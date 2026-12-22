#![forbid(unsafe_code)]
#[cfg(feature = "desktop")]
pub mod app;
#[cfg(feature = "desktop")]
pub mod audio;
pub mod content;
pub mod engine;
pub mod export;
#[cfg(feature = "desktop")]
mod kit_view;
pub mod model;
pub mod plugin;
#[cfg(feature = "desktop")]
pub mod ui;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, BoxError>;
