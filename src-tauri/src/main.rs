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
mod system;
#[cfg(test)]
mod test_support;
mod tray;
#[cfg(windows)]
mod win_theme;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use tauri::image::Image;
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tracing::{error, info, warn};

use config::ConfigStore;
use config::Platform;
use messages::Text;
use player::Player;
use shortcuts::{ActionEvent, KeyState, ShortcutManager, Status};
use tray::TrayEvent;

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
        .invoke_handler(tauri::generate_handler![texts])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = init_data(app);
            let log_path = logging::log_path(&data_dir);

            // The fixed knob until the volume is known (SPEC §6 *Icône*);
            // Windows' own images replace it in `tray::install`.
            let tray_icon = TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/tray-36.png"))?)
                .icon_as_template(true)
                .tooltip("SCVC")
                .build(app)?;

            let config = app.state::<ConfigStore>().get();
            let player = match player::start(app.handle(), &config) {
                Ok(player) => Some(player),
                Err(e) => {
                    error!("cannot start the player threads, shortcuts are off: {e}");
                    None
                }
            };
            let version = app.package_info().version.to_string();
            let handle = app.handle().clone();
            let menu_player = player.clone();
            tray::install(&tray_icon, &version, move |event| {
                on_tray_event(&handle, menu_player.as_ref(), &log_path, event);
            })?;
            if let Some(player) = &player {
                let watcher = player.clone();
                system::watch(move |event| watcher.system(event));
                register_shortcuts(app, player.clone());
            }
            dev::start_if_requested(app.handle(), player.as_ref());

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
    let (lang, preferred) = messages::init();
    info!("language: {} (system: {})", lang.code(), preferred.join(", "));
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
/// the player controller. The registered ones show in the tray menu.
fn register_shortcuts(app: &App, player: Player) {
    let config = app.state::<ConfigStore>().get();
    let shortcuts = ShortcutManager::new(move |event: ActionEvent| {
        if event.state != KeyState::Released {
            player.send(event.action);
        }
    });
    let registered = shortcuts
        .register(app.handle(), &config.shortcuts)
        .into_iter()
        .filter(|s| s.status == Status::Registered)
        .filter_map(|s| Some((s.action, shortcuts::parse(&s.text, Platform::CURRENT).ok()??)))
        .collect();
    tray::set_shortcuts(app.handle(), registered);
    app.manage(shortcuts);
}

/// What the tray menu asks for.
fn on_tray_event(app: &AppHandle, player: Option<&Player>, log_path: &std::path::Path, event: TrayEvent) {
    match event {
        TrayEvent::Opened => {
            if let Some(player) = player {
                player.menu_opened();
            }
        }
        TrayEvent::Command(action) => {
            info!("{action} from the menu");
            match player {
                Some(player) => player.send(action),
                None => warn!("no player controller, {action} dropped"),
            }
        }
        TrayEvent::Settings => open_settings(app),
        TrayEvent::OpenLog => open_with_default_app(log_path.into()),
        TrayEvent::Updates => open_with_default_app(tray::RELEASES_URL.into()),
        #[cfg(target_os = "macos")]
        TrayEvent::AllowAutomation => open_with_default_app(tray::AUTOMATION_SETTINGS_URL.into()),
        #[cfg(target_os = "macos")]
        TrayEvent::AllowLocalNetwork => open_with_default_app(tray::LOCAL_NETWORK_SETTINGS_URL.into()),
        #[cfg(not(target_os = "macos"))]
        TrayEvent::AllowAutomation | TrayEvent::AllowLocalNetwork => {}
        TrayEvent::Quit => {
            info!("quit requested from the menu");
            app.exit(0)
        }
    }
}

/// Opens a file or a URL with the OS default app (Console for `.log` on
/// macOS, the browser, System Settings), off the main thread so the child
/// can be waited for.
fn open_with_default_app(path: OsString) {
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
        Ok(status) => warn!("{OPENER} {} failed: {status}", path.to_string_lossy()),
        Err(e) => warn!("cannot run {OPENER} {}: {e}", path.to_string_lossy()),
    });
}

/// The Settings webview's language and texts (SPEC §1 *Langues*, D3):
/// `invoke("texts")` gives `{ lang: "fr", texts: { NoPlayer: "…", … } }`.
#[tauri::command]
fn texts() -> messages::Texts {
    messages::Texts::current()
}

/// Opens the settings window, or focuses it if already open. The window is
/// destroyed on close, so no webview lives while it is hidden.
fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        let _ = window.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, SETTINGS_LABEL, WebviewUrl::App("index.html".into()))
        .title(Text::SettingsTitle.get())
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
