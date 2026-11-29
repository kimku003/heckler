use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let test = MenuItem::with_id(app, "test", "Send test", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&test, &settings, &quit])?;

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

fn show_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
