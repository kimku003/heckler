use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("notification failed: {0}")]
    Notification(#[from] tauri_plugin_notification::Error),
}
