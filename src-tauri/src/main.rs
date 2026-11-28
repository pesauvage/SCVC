// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod osd;
mod osd_spike;

use std::time::Duration;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const SETTINGS_LABEL: &str = "settings";

/// Benchmark hook for step 1: `scvc --bench-settings` opens the settings window
/// after 10 s and closes it 10 s later, so memory can be measured before,
/// during and after the webview's lifetime.
const BENCH_FLAG: &str = "--bench-settings";

fn main() {
    tauri::Builder::default()
        // A second launch focuses the running instance by opening its settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_settings(app);
        }))
        .plugin(osd_spike::plugin())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let header = MenuItem::with_id(app, "header", "SCVC — squelette", false, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&header, &separator, &settings, &quit])?;

            TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .icon_as_template(true)
                .tooltip("SCVC")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "settings" => open_settings(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            osd_spike::start_demo_if_requested(app.handle());

            if std::env::args().any(|a| a == BENCH_FLAG) {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(10));
                    open_settings(&handle);
                    std::thread::sleep(Duration::from_secs(10));
                    if let Some(window) = handle.get_webview_window(SETTINGS_LABEL) {
                        let _ = window.destroy();
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application")
        .run(|_app, event| {
            // Closing the last window must not quit a tray-only app;
            // only an explicit exit (Quitter) carries an exit code.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}

/// Opens the settings window, or focuses it if already open. The window is
/// destroyed on close, so no webview lives while it is hidden.
fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        let _ = window.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App("index.html".into()))
        .title("SCVC — Réglages")
        .inner_size(480.0, 360.0)
        .resizable(false)
        .build();
    if let Ok(window) = built {
        // An agent app (no Dock icon) must be activated for its window to come to front.
        #[cfg(target_os = "macos")]
        let _ = app.show();
        let _ = window.set_focus();
    }
}
