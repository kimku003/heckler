use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    notify,
    settings::{self, Settings},
    state::AppState,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub paused: bool,
    pub snooze_until: Option<String>,
    pub next_fire_at: Option<String>,
    pub bank_size: usize,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    let settings = state.settings.subscribe();
    settings.borrow().clone()
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
) -> Result<Settings, String> {
    settings.validate();
    settings::save(&app, &settings).map_err(|error| error.to_string())?;
    state.settings.send_replace(settings.clone());

    app.emit("settings-changed", settings.clone())
        .map_err(|error| format!("failed to emit settings-changed event: {error}"))?;

    emit_status(&app)?;
    crate::tray::refresh(&app);

    Ok(settings)
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> Result<Status, String> {
    status_from_state(&state)
}

#[tauri::command]
pub fn send_test_notification(app: AppHandle) -> Result<(), String> {
    let (title, body) = notify::test_message();
    notify::send(&app, title, body).map_err(|error| error.to_string())
}

pub fn emit_status(app: &AppHandle) -> Result<(), String> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| "application state is unavailable".to_owned())?;
    let status = status_from_state(&state)?;
    app.emit("status-changed", status)
        .map_err(|error| format!("failed to emit status-changed event: {error}"))
}

fn status_from_state(state: &AppState) -> Result<Status, String> {
    let receiver = state.settings.subscribe();
    let settings = receiver.borrow().clone();
    let runtime = state
        .runtime
        .lock()
        .map_err(|error| format!("failed to read scheduler status: {error}"))?;

    Ok(Status {
        paused: settings.paused,
        snooze_until: settings.snooze_until,
        next_fire_at: runtime.next_fire_at.map(|time| time.to_rfc3339()),
        bank_size: state.bank.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Status, status_from_state};
    use crate::{messages::Message, settings::Settings, state::AppState};
    use std::{sync::Arc, sync::Mutex};
    use tokio::sync::watch;

    #[test]
    fn status_uses_camel_case_ipc_field_names() {
        let status = Status {
            paused: false,
            snooze_until: None,
            next_fire_at: None,
            bank_size: 34,
        };
        let json = serde_json::to_value(status).expect("status serializes");

        assert_eq!(json["bankSize"], 34);
        assert_eq!(json["nextFireAt"], serde_json::Value::Null);
        assert_eq!(json["snoozeUntil"], serde_json::Value::Null);
    }

    #[test]
    fn status_includes_runtime_and_bank_data() {
        let (settings, _) = watch::channel(Settings::default());
        let state = AppState {
            settings,
            runtime: Mutex::default(),
            bank: Arc::new(Vec::<Message>::new()),
        };

        let status = status_from_state(&state).expect("runtime lock is available");
        assert!(!status.paused);
        assert_eq!(status.bank_size, 0);
        assert_eq!(status.next_fire_at, None);
    }
}
