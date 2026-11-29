// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;

pub mod commands;
pub mod error;
pub mod messages;
pub mod notify;
pub mod scheduler;
pub mod settings;
pub mod state;
mod tray;

fn run_first_run(
    app: &AppHandle,
    settings: &mut settings::Settings,
) -> Result<(), error::AppError> {
    if !settings.show_welcome {
        return Ok(());
    }

    settings.show_welcome = false;
    settings::save(app, settings)?;

    match notify::ensure_permission(app) {
        Ok(true) => {
            let (title, body) = notify::welcome_message();
            if let Err(error) = notify::send(app, title, body) {
                log::error!("failed to send first-run welcome notification: {error}");
            }
        }
        Ok(false) => log::info!("welcome notification skipped because permission was not granted"),
        Err(error) => log::error!("failed to request first-run notification permission: {error}"),
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = window.show() {
                    log::error!("failed to show settings window for second instance: {error}");
                }
                if let Err(error) = window.set_focus() {
                    log::error!("failed to focus settings window for second instance: {error}");
                }
            } else {
                log::error!("settings window missing when second instance was launched");
            }
        }))
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let builtin_messages = messages::load_builtin(app.handle());
            let custom_messages = messages::load_custom(app.handle());
            let bank = messages::merge_custom(&builtin_messages, &custom_messages);
            log::info!(
                "loaded {} messages, including {} custom",
                bank.len(),
                custom_messages.len()
            );
            let mut settings = settings::load(app.handle())?;
            let autostart_enabled = app.autolaunch().is_enabled().map_err(|error| {
                log::error!("failed to read autostart state during startup: {error}");
                error
            })?;
            if settings.autostart != autostart_enabled {
                settings.autostart = autostart_enabled;
                settings::save(app.handle(), &settings)?;
            }
            run_first_run(app.handle(), &mut settings)?;
            let (settings_tx, settings_rx) = tokio::sync::watch::channel(settings);
            app.manage(state::AppState {
                settings: settings_tx,
                runtime: std::sync::Mutex::default(),
                bank: std::sync::RwLock::new(bank),
                custom_messages_lock: std::sync::Mutex::default(),
            });
            tray::build(app.handle())?;
            tauri::async_runtime::spawn(scheduler::run(app.handle().clone(), settings_rx));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::set_paused,
            commands::snooze,
            commands::set_autostart,
            commands::list_custom_messages,
            commands::add_custom_message,
            commands::remove_custom_message,
            commands::get_status,
            commands::send_test_notification
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
