use crate::error::AppError;
use tauri::AppHandle;
use tauri_plugin_notification::{NotificationExt, PermissionState};

pub fn test_message() -> (&'static str, &'static str) {
    ("Heckler", "You suck at programming.")
}

pub fn welcome_message() -> (&'static str, &'static str) {
    (
        "Heckler",
        "Welcome to Heckler. Your code is about to get roasted.",
    )
}

pub fn send(app: &AppHandle, title: &str, body: &str) -> Result<(), AppError> {
    match app.notification().builder().title(title).body(body).show() {
        Ok(()) => {
            log::info!("notification sent: title={title}");
            Ok(())
        }
        Err(error) => {
            log::error!("failed to send notification (title={title}): {error}");
            Err(AppError::Notification(error))
        }
    }
}

pub fn ensure_permission(app: &AppHandle) -> Result<bool, AppError> {
    match app.notification().request_permission() {
        Ok(PermissionState::Granted) => {
            log::info!("notification permission granted");
            Ok(true)
        }
        Ok(_) => {
            log::warn!("notification permission not granted");
            Ok(false)
        }
        Err(error) => {
            log::error!("failed to request notification permission: {error}");
            Err(AppError::Notification(error))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{test_message, welcome_message};

    #[test]
    fn test_notification_uses_required_copy() {
        assert_eq!(test_message(), ("Heckler", "You suck at programming."));
    }

    #[test]
    fn welcome_notification_has_playful_onboarding_copy() {
        assert_eq!(
            welcome_message(),
            (
                "Heckler",
                "Welcome to Heckler. Your code is about to get roasted."
            )
        );
    }
}
