// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod control;
mod dev;
mod logging;
mod messages;
mod osd;
mod player;
mod shortcuts;
mod sonos;
#[cfg(any(target_os = "macos", windows))]
mod spotify_cli;
#[cfg(target_os = "macos")]
mod spotify_mac;
#[cfg(windows)]
mod spotify_win;
/// The local Spotify app of this OS (SPEC §4 *App Spotify locale*).
#[cfg(target_os = "macos")]
use spotify_mac as spotify_app;
#[cfg(windows)]
use spotify_win as spotify_app;
#[cfg(test)]
mod test_support;
mod tray_icon;
#[cfg(windows)]
mod win_theme;

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tracing::{error, info, warn};

use config::ConfigStore;
use player::{Player, TrayLines};
use shortcuts::{ActionEvent, KeyState, ShortcutManager};

const SETTINGS_LABEL: &str = "settings";

/// Benchmark hook for step 1: `scvc --bench-settings` opens the settings window
/// after 10 s and closes it 10 s later, so memory can be measured before,
/// during and after the webview's lifetime.
const BENCH_FLAG: &str = "--bench-settings";

fn main() {
    sonos::cli::exit_if_requested();
    #[cfg(any(target_os = "macos", windows))]
    spotify_cli::run_if_requested(); // dev tool, exits
    tauri::Builder::default()
        // A second launch focuses the running instance by opening its settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_settings(app);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = init_data(app);
            let log_path = logging::log_path(&data_dir);

            let header = MenuItem::with_id(app, "header", player::SEARCHING, false, None::<&str>)?;
            // Prepended above the header while there is an error (SPEC §5).
            let error_line = MenuItem::with_id(app, "error", "", false, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
            let open_log = MenuItem::with_id(app, "open_log", "Ouvrir le journal", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&header, &separator, &settings, &open_log, &quit])?;

            TrayIconBuilder::with_id("main")
                .icon(tray_icon::image(false)?)
                .icon_as_template(tray_icon::TEMPLATE)
                .tooltip("SCVC")
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "settings" => open_settings(app),
                    "open_log" => open_with_default_app(log_path.clone()),
                    "quit" => {
                        info!("quit requested from the menu");
                        app.exit(0)
                    }
                    _ => {}
                })
                .build(app)?;
            #[cfg(windows)]
            tray_icon::follow_theme(app.handle());

            let config = app.state::<ConfigStore>().get();
            let tray = TrayLines { menu, header, error: error_line };
            match player::start(app.handle(), &config, tray) {
                Ok(player) => {
                    register_shortcuts(app, player.clone());
                    dev::start_if_requested(app.handle(), Some(&player));
                }
                Err(e) => {
                    error!("cannot start the player threads, shortcuts are off: {e}");
                    dev::start_if_requested(app.handle(), None);
                }
            }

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

/// Creates the data folder, starts logging, then loads the config into the
/// managed state. Logging comes first so config warnings reach the log.
/// Returns the data folder.
fn init_data(app: &App) -> PathBuf {
    let data_dir = config::data_dir();
    let prepared = config::prepare_data_dir(&data_dir);
    let logging = logging::init(&data_dir);

    info!("SCVC {} starting, data folder {}", env!("CARGO_PKG_VERSION"), data_dir.display());
    match prepared {
        Ok(Some(mode)) => warn!("data folder permissions were {mode:o}, restricted to 700"),
        Ok(None) => {}
        Err(e) => error!("cannot create the data folder: {e}"),
    }
    if let Err(e) = logging {
        error!("cannot open the log file, logging to stderr only: {e}");
    }

    let store = ConfigStore::load(data_dir.clone());
    let config = store.get();
    info!(
        "config: volume_step={} osd={} (width {} pt, scroll {} pt/s, player name {}) sonos={} ({} manual hosts) spotify_api={}",
        config.volume_step,
        config.osd_enabled,
        config.osd_width,
        config.osd_scroll_speed,
        config.osd_show_player,
        config.sonos_enabled,
        config.sonos_hosts.len(),
        config.spotify_api.enabled
    );
    app.manage(store);
    data_dir
}

/// Registers the shortcuts of the config; their presses and repeats go to
/// the player controller.
fn register_shortcuts(app: &App, player: Player) {
    let config = app.state::<ConfigStore>().get();
    let shortcuts = ShortcutManager::new(move |event: ActionEvent| {
        if event.state != KeyState::Released {
            player.send(event.action);
        }
    });
    shortcuts.register(app.handle(), &config.shortcuts);
    app.manage(shortcuts);
}

/// Opens a file with the OS default app (Console for `.log` on macOS),
/// off the main thread so the child can be waited for.
fn open_with_default_app(path: PathBuf) {
    const OPENER: &str = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::thread::spawn(move || match Command::new(OPENER).arg(&path).status() {
        // explorer exits with 1 even when it succeeds.
        Ok(status) if status.success() || cfg!(windows) => {}
        Ok(status) => warn!("{OPENER} {} failed: {status}", path.display()),
        Err(e) => warn!("cannot run {OPENER} {}: {e}", path.display()),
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
