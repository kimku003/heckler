use chrono::{DateTime, Local};
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

use crate::state::AppState;

struct StatusMenuItem(MenuItem<tauri::Wry>);
struct PauseMenuItem(MenuItem<tauri::Wry>);
struct TrayIconState(tauri::tray::TrayIcon<tauri::Wry>);

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(
        app,
        "status",
        "Scheduling next roast...",
        false,
        None::<&str>,
    )?;
    let pause = MenuItem::with_id(app, "pause_toggle", "Pause", true, None::<&str>)?;
    let snooze_1h = MenuItem::with_id(app, "snooze_1h", "Snooze 1 hour", true, None::<&str>)?;
    let snooze_4h = MenuItem::with_id(app, "snooze_4h", "Snooze 4 hours", true, None::<&str>)?;
    let snooze_tomorrow = MenuItem::with_id(
        app,
        "snooze_tomorrow",
        "Snooze until tomorrow 08:00",
        true,
        None::<&str>,
    )?;
    let test = MenuItem::with_id(app, "test", "Send test", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &pause,
            &snooze_1h,
            &snooze_4h,
            &snooze_tomorrow,
            &test,
            &settings,
            &quit,
        ],
    )?;
    app.manage(StatusMenuItem(status));
    app.manage(PauseMenuItem(pause));

    let mut tray = TrayIconBuilder::with_id("heckler-tray")
        .menu(&menu)
        .tooltip("Heckler");

    #[cfg(target_os = "macos")]
    {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;
        tray = tray.icon_templated(icon);
    }

    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    let tray = tray
        .on_menu_event(|app, event| match event.id.as_ref() {
            "pause_toggle" => toggle_pause(app),
            "snooze_1h" => {
                if let Err(error) = crate::commands::snooze_for_app(app, 60) {
                    log::error!("failed to snooze for one hour: {error}");
                }
            }
            "snooze_4h" => {
                if let Err(error) = crate::commands::snooze_for_app(app, 240) {
                    log::error!("failed to snooze for four hours: {error}");
                }
            }
            "snooze_tomorrow" => {
                if let Err(error) = crate::commands::snooze_until_tomorrow_from_app(app) {
                    log::error!("failed to snooze until tomorrow: {error}");
                }
            }
            "test" => {
                log::info!("Tray test notification requested");
                let (title, body) = crate::notify::test_message();
                if let Err(error) = crate::notify::send(app, title, body) {
                    log::error!("failed to send tray test notification: {error}");
                }
            }
            "settings" => show_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    app.manage(TrayIconState(tray));

    Ok(())
}

pub fn refresh(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        log::error!("application state missing while refreshing tray status");
        return;
    };

    let settings = state.settings.subscribe();
    let paused = settings.borrow().paused;
    let next_fire_at = match state.runtime.lock() {
        Ok(runtime) => runtime.next_fire_at,
        Err(error) => {
            log::error!("scheduler runtime lock is poisoned: {error}");
            return;
        }
    };

    let Some(status) = app.try_state::<StatusMenuItem>() else {
        log::error!("tray status menu item is missing");
        return;
    };
    let text = status_text(next_fire_at, Local::now(), paused);
    if let Err(error) = status.0.set_text(text.clone()) {
        log::error!("failed to refresh tray status: {error}");
    }

    let Some(tray) = app.try_state::<TrayIconState>() else {
        log::error!("tray icon is missing");
        return;
    };
    if let Err(error) = tray.0.set_tooltip(Some(text)) {
        log::error!("failed to refresh tray tooltip: {error}");
    }

    let Some(pause) = app.try_state::<PauseMenuItem>() else {
        log::error!("tray pause menu item is missing");
        return;
    };
    let pause_label = if paused { "Resume" } else { "Pause" };
    if let Err(error) = pause.0.set_text(pause_label) {
        log::error!("failed to refresh tray pause label: {error}");
    }
}

fn toggle_pause(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        log::error!("application state missing while toggling pause");
        return;
    };
    let settings = state.settings.subscribe();
    let paused = settings.borrow().paused;
    if let Err(error) = crate::commands::set_paused_from_app(app, !paused) {
        log::error!("failed to toggle pause: {error}");
    }
}

fn status_text(
    next_fire_at: Option<DateTime<Local>>,
    now: DateTime<Local>,
    paused: bool,
) -> String {
    if paused {
        return "Paused".to_owned();
    }

    match next_fire_at {
        Some(target) => {
            let seconds = target.signed_duration_since(now).num_seconds().max(0);
            let minutes = seconds.saturating_add(59) / 60;
            format!("Next roast in ~{minutes} min")
        }
        None => "Scheduling next roast...".to_owned(),
    }
}

fn show_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};

    use super::status_text;

    #[test]
    fn status_line_formats_approximate_minutes_until_next_fire() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 15, 9, 0, 0)
            .single()
            .expect("test datetime is valid");
        let next_fire_at = Local
            .with_ymd_and_hms(2026, 1, 15, 9, 34, 20)
            .single()
            .expect("test datetime is valid");

        assert_eq!(
            status_text(Some(next_fire_at), now, false),
            "Next roast in ~35 min"
        );
    }

    #[test]
    fn status_line_shows_paused_state() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 15, 9, 0, 0)
            .single()
            .expect("test datetime is valid");

        assert_eq!(status_text(None, now, true), "Paused");
    }
}
