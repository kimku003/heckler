use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("notification failed: {0}")]
    Notification(#[from] tauri_plugin_notification::Error),
    #[error("settings storage failed: {0}")]
    SettingsStore(#[from] tauri_plugin_store::Error),
    #[error("settings serialization failed: {0}")]
    SettingsJson(#[from] serde_json::Error),
}
