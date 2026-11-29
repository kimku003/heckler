use chrono::{Duration, Local};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;

use crate::{
    messages::{self, Category, Message},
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
    settings: Settings,
) -> Result<Settings, String> {
    persist_settings(&app, &state, settings)
}

#[tauri::command]
pub fn set_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<Status, String> {
    let mut settings = settings_from_state(&state);
    settings.paused = paused;
    persist_settings(&app, &state, settings)?;
    status_from_state(&state)
}

#[tauri::command]
pub fn snooze(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: Option<u32>,
    until_tomorrow: bool,
) -> Result<Status, String> {
    snooze_with_state(&app, &state, minutes, until_tomorrow)
}

#[tauri::command]
pub fn set_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|error| format!("failed to update autostart: {error}"))?;

    let actual_enabled = autolaunch
        .is_enabled()
        .map_err(|error| format!("failed to read autostart state: {error}"))?;
    let mut settings = settings_from_state(&state);
    settings.autostart = actual_enabled;
    persist_settings(&app, &state, settings)?;
    Ok(actual_enabled)
}

#[tauri::command]
pub fn list_custom_messages(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<Message>, String> {
    let _guard = state
        .custom_messages_lock
        .lock()
        .map_err(|error| format!("failed to access custom messages: {error}"))?;
    messages::read_custom(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn add_custom_message(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    category: Category,
    intensity: u8,
) -> Result<Message, String> {
    let _guard = state
        .custom_messages_lock
        .lock()
        .map_err(|error| format!("failed to update custom messages: {error}"))?;
    let message = Message {
        id: messages::generate_custom_id(),
        text: text.trim().to_owned(),
        category,
        intensity,
        lang: "en".to_owned(),
    };
    messages::validate_custom_message(&message).map_err(|error| error.to_owned())?;

    let mut custom = messages::read_custom(&app).map_err(|error| error.to_string())?;
    custom.push(message.clone());
    messages::save_custom(&app, &custom).map_err(|error| error.to_string())?;
    refresh_message_bank(&app, &state, &custom)?;

    Ok(message)
}

#[tauri::command]
pub fn remove_custom_message(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    if !id.starts_with("custom-") {
        return Err("only custom messages can be removed".to_owned());
    }

    let _guard = state
        .custom_messages_lock
        .lock()
        .map_err(|error| format!("failed to update custom messages: {error}"))?;
    let mut custom = messages::read_custom(&app).map_err(|error| error.to_string())?;
    let previous_len = custom.len();
    custom.retain(|message| message.id != id);
    if custom.len() == previous_len {
        return Err("custom message not found".to_owned());
    }

    messages::save_custom(&app, &custom).map_err(|error| error.to_string())?;
    refresh_message_bank(&app, &state, &custom)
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

pub fn set_paused_from_app(app: &AppHandle, paused: bool) -> Result<(), String> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| "application state is unavailable".to_owned())?;
    let mut settings = settings_from_state(&state);
    settings.paused = paused;
    persist_settings(app, &state, settings).map(|_| ())
}

pub fn snooze_for_app(app: &AppHandle, minutes: u32) -> Result<(), String> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| "application state is unavailable".to_owned())?;
    snooze_with_state(app, &state, Some(minutes), false).map(|_| ())
}

pub fn snooze_until_tomorrow_from_app(app: &AppHandle) -> Result<(), String> {
    let state = app
        .try_state::<AppState>()
        .ok_or_else(|| "application state is unavailable".to_owned())?;
    snooze_with_state(app, &state, None, true).map(|_| ())
}

fn persist_settings(
    app: &AppHandle,
    state: &AppState,
    mut settings: Settings,
) -> Result<Settings, String> {
    settings.validate();
    settings::save(app, &settings).map_err(|error| error.to_string())?;
    state.settings.send_replace(settings.clone());

    app.emit("settings-changed", settings)
        .map_err(|error| format!("failed to emit settings-changed event: {error}"))?;
    emit_status(app)?;
    crate::tray::refresh(app);
    Ok(state.settings.subscribe().borrow().clone())
}

fn snooze_with_state(
    app: &AppHandle,
    state: &AppState,
    minutes: Option<u32>,
    until_tomorrow: bool,
) -> Result<Status, String> {
    let snooze_until = snooze_deadline(minutes, until_tomorrow, Local::now())?;
    let mut settings = settings_from_state(state);
    settings.snooze_until = Some(snooze_until.to_rfc3339());
    persist_settings(app, state, settings)?;
    status_from_state(state)
}

fn snooze_deadline(
    minutes: Option<u32>,
    until_tomorrow: bool,
    now: chrono::DateTime<Local>,
) -> Result<chrono::DateTime<Local>, String> {
    if until_tomorrow {
        if minutes.is_some() {
            return Err("choose either a snooze duration or until tomorrow".to_owned());
        }
        return crate::scheduler::tomorrow_at_eight(now).map_err(|error| error.to_string());
    }

    let minutes = minutes.ok_or_else(|| "snooze duration is required".to_owned())?;
    if minutes == 0 {
        return Err("snooze duration must be at least one minute".to_owned());
    }
    now.checked_add_signed(Duration::minutes(i64::from(minutes)))
        .ok_or_else(|| "snooze time is outside the supported range".to_owned())
}

fn settings_from_state(state: &AppState) -> Settings {
    let settings = state.settings.subscribe();
    settings.borrow().clone()
}

fn refresh_message_bank(
    app: &AppHandle,
    state: &AppState,
    custom: &[Message],
) -> Result<(), String> {
    let builtin = state
        .bank
        .read()
        .map_err(|error| format!("failed to read message bank: {error}"))?
        .iter()
        .filter(|message| !message.id.starts_with("custom-"))
        .cloned()
        .collect::<Vec<_>>();
    let merged = messages::merge_custom(&builtin, custom);
    let mut bank = state
        .bank
        .write()
        .map_err(|error| format!("failed to update message bank: {error}"))?;
    *bank = merged;
    drop(bank);
    emit_status(app)
}

fn status_from_state(state: &AppState) -> Result<Status, String> {
    let settings = settings_from_state(state);
    let runtime = state
        .runtime
        .lock()
        .map_err(|error| format!("failed to read scheduler status: {error}"))?;
    let bank_size = state
        .bank
        .read()
        .map_err(|error| format!("failed to read message bank: {error}"))?
        .len();

    Ok(Status {
        paused: settings.paused,
        snooze_until: settings.snooze_until,
        next_fire_at: runtime.next_fire_at.map(|time| time.to_rfc3339()),
        bank_size,
    })
}

#[cfg(test)]
mod tests {
    use super::{Status, snooze_deadline, status_from_state};
    use crate::{messages::Message, settings::Settings, state::AppState};
    use chrono::{Datelike, Duration, Local, TimeZone};
    use std::sync::{Mutex, RwLock};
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
            bank: RwLock::new(Vec::<Message>::new()),
            custom_messages_lock: Mutex::default(),
        };

        let status = status_from_state(&state).expect("runtime lock is available");
        assert!(!status.paused);
        assert_eq!(status.bank_size, 0);
        assert_eq!(status.next_fire_at, None);
    }

    #[test]
    fn snooze_deadline_supports_duration_and_tomorrow() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 15, 21, 30, 0)
            .single()
            .expect("test datetime is valid");

        assert_eq!(
            snooze_deadline(Some(60), false, now).expect("one hour is valid"),
            now + Duration::hours(1)
        );
        let tomorrow = snooze_deadline(None, true, now).expect("tomorrow's local time is valid");
        assert_eq!(tomorrow.date_naive().day(), 16);
        assert_eq!(
            tomorrow.time(),
            chrono::NaiveTime::from_hms_opt(8, 0, 0).expect("08:00 is a valid time")
        );
    }

    #[test]
    fn snooze_deadline_rejects_missing_zero_and_conflicting_arguments() {
        let now = Local::now();

        assert!(snooze_deadline(None, false, now).is_err());
        assert!(snooze_deadline(Some(0), false, now).is_err());
        assert!(snooze_deadline(Some(60), true, now).is_err());
    }
}
