//! The tray icon's image (SPEC §6 *Icône*), the knob Tray-2b:
//! - macOS: a template image, tinted by the system;
//! - Windows: a PNG in the taskbar's colours (a dark glyph on a light
//!   taskbar, a light one on a dark taskbar), at the notification area's
//!   size (16 px at 100 %, 24 px at 150 %…), changed when the theme
//!   changes.
//!
//! `badge` gives the error badge (P1), for D2; so does the icon that shows
//! the volume.

#[cfg(not(windows))]
use tauri::image::Image;

/// macOS tints a template image itself; Windows shows the colours.
pub const TEMPLATE: bool = cfg!(target_os = "macos");

/// The image to show now.
#[cfg(not(windows))]
pub fn image(badge: bool) -> tauri::Result<Image<'static>> {
    let bytes: &'static [u8] = if badge {
        include_bytes!("../icons/tray-badge-36.png")
    } else {
        include_bytes!("../icons/tray-36.png")
    };
    Image::from_bytes(bytes)
}

#[cfg(windows)]
pub use self::windows::{follow_theme, image};

/// Sizes of the Windows PNGs, in pixels: 16 px at 100 % to 48 px at 300 %.
const SIZES: [u32; 6] = [16, 20, 24, 32, 40, 48];

/// The Windows PNG for a notification area at `dpi`: the smallest at least
/// as big as the icon there (Windows shrinks a bigger one better than it
/// enlarges a smaller one), the biggest past 300 %.
#[cfg_attr(not(windows), allow(dead_code))]
fn size_for(dpi: u32) -> u32 {
    let wanted = (16 * dpi.max(96)).div_ceil(96);
    SIZES.into_iter().find(|&size| size >= wanted).unwrap_or(SIZES[SIZES.len() - 1])
}

#[cfg(windows)]
mod windows {
    use std::sync::OnceLock;

    use tauri::image::Image;
    use tauri::AppHandle;
    use tracing::{info, warn};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, FindWindowW, RegisterClassExW, WM_SETTINGCHANGE, WNDCLASSEXW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    use super::{size_for, SIZES};
    use crate::win_theme;

    /// `[light glyph][badge][size]`, in the order of [`SIZES`].
    const PNGS: [[[&[u8]; 6]; 2]; 2] = [
        [
            [
                include_bytes!("../icons/windows-tray/dark-16.png"),
                include_bytes!("../icons/windows-tray/dark-20.png"),
                include_bytes!("../icons/windows-tray/dark-24.png"),
                include_bytes!("../icons/windows-tray/dark-32.png"),
                include_bytes!("../icons/windows-tray/dark-40.png"),
                include_bytes!("../icons/windows-tray/dark-48.png"),
            ],
            [
                include_bytes!("../icons/windows-tray/dark-badge-16.png"),
                include_bytes!("../icons/windows-tray/dark-badge-20.png"),
                include_bytes!("../icons/windows-tray/dark-badge-24.png"),
                include_bytes!("../icons/windows-tray/dark-badge-32.png"),
                include_bytes!("../icons/windows-tray/dark-badge-40.png"),
                include_bytes!("../icons/windows-tray/dark-badge-48.png"),
            ],
        ],
        [
            [
                include_bytes!("../icons/windows-tray/light-16.png"),
                include_bytes!("../icons/windows-tray/light-20.png"),
                include_bytes!("../icons/windows-tray/light-24.png"),
                include_bytes!("../icons/windows-tray/light-32.png"),
                include_bytes!("../icons/windows-tray/light-40.png"),
                include_bytes!("../icons/windows-tray/light-48.png"),
            ],
            [
                include_bytes!("../icons/windows-tray/light-badge-16.png"),
                include_bytes!("../icons/windows-tray/light-badge-20.png"),
                include_bytes!("../icons/windows-tray/light-badge-24.png"),
                include_bytes!("../icons/windows-tray/light-badge-32.png"),
                include_bytes!("../icons/windows-tray/light-badge-40.png"),
                include_bytes!("../icons/windows-tray/light-badge-48.png"),
            ],
        ],
    ];

    /// The image for the taskbar's theme and scale now.
    pub fn image(badge: bool) -> tauri::Result<Image<'static>> {
        let light_glyph = win_theme::system_is_dark();
        let size = size_for(taskbar_dpi());
        let index = SIZES.iter().position(|&s| s == size).unwrap_or(0);
        Image::from_bytes(PNGS[usize::from(light_glyph)][usize::from(badge)][index])
    }

    /// The taskbar's DPI: the notification area is on it.
    fn taskbar_dpi() -> u32 {
        let dpi = match unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) } {
            Ok(taskbar) => unsafe { GetDpiForWindow(taskbar) },
            Err(_) => 0,
        };
        if dpi > 0 {
            dpi
        } else {
            unsafe { GetDpiForSystem() }
        }
    }

    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// Swaps the icon when the Windows mode changes (light or dark
    /// taskbar). A hidden window receives the broadcast; call it on the
    /// main thread, once the tray icon exists.
    pub fn follow_theme(app: &AppHandle) {
        if APP.set(app.clone()).is_err() {
            return;
        }
        let created = (|| -> windows::core::Result<HWND> {
            let instance = unsafe { GetModuleHandleW(None)? };
            let class_name = w!("SCVC_THEME");
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            unsafe { RegisterClassExW(&class) };
            // A top-level window (never shown): message-only windows do not
            // get broadcasts.
            unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    class_name,
                    w!("SCVC theme"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )
            }
        })();
        match created {
            Ok(_) => info!("tray: follows the Windows mode, {} px icon", size_for(taskbar_dpi())),
            Err(e) => warn!("tray: cannot follow the Windows mode: {e}"),
        }
    }

    unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message == WM_SETTINGCHANGE && lparam.0 != 0 {
            let area = unsafe { PCWSTR(lparam.0 as *const u16).to_string() }.unwrap_or_default();
            // Sent when the Windows mode (or the accent) changes.
            if area == "ImmersiveColorSet" {
                if let Some(app) = APP.get() {
                    let icon = image(false);
                    match (app.tray_by_id("main"), icon) {
                        (Some(tray), Ok(icon)) => {
                            if let Err(e) = tray.set_icon(Some(icon)) {
                                warn!("tray: cannot change the icon: {e}");
                            }
                        }
                        (_, Err(e)) => warn!("tray: cannot load the icon: {e}"),
                        (None, _) => {}
                    }
                }
            }
        }
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_icon_sizes_follow_the_scale() {
        let sizes: Vec<u32> = [96, 120, 144, 168, 192, 240, 288, 384, 0].into_iter().map(size_for).collect();
        assert_eq!(sizes, [16, 20, 24, 32, 32, 40, 48, 48, 16]);
    }
}
