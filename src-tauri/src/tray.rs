use chrono::{DateTime, Local};
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

use crate::state::AppState;

struct StatusMenuItem(MenuItem<tauri::Wry>);

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(
        app,
        "status",
        "Scheduling next roast...",
        false,
        None::<&str>,
    )?;
    let test = MenuItem::with_id(app, "test", "Send test", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status, &test, &settings, &quit])?;
    app.manage(StatusMenuItem(status));

    let mut tray = TrayIconBuilder::with_id("heckler-tray")
        .menu(&menu)
        .tooltip("Heckler");

    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.on_menu_event(|app, event| match event.id.as_ref() {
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

    Ok(())
}

pub fn refresh(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        log::error!("application state missing while refreshing tray status");
        return;
    };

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
    if let Err(error) = status.0.set_text(status_text(next_fire_at, Local::now())) {
        log::error!("failed to refresh tray status: {error}");
    }
}

fn status_text(next_fire_at: Option<DateTime<Local>>, now: DateTime<Local>) -> String {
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
            status_text(Some(next_fire_at), now),
            "Next roast in ~35 min"
        );
    }
}
