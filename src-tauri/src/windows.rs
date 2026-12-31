//! The four windows. `banner` and `picker` never take focus: on Windows they are created
//! non-focusable (`WS_EX_NOACTIVATE`) and shown with `SetWindowPos(SWP_NOACTIVATE | SWP_SHOWWINDOW)`;
//! on macOS they are non-activating `NSPanel`s shown with `orderFrontRegardless`.
//! Everything here runs on the main thread.
//!
//! No window exists in the background, so that the web view's processes do not run: each is
//! created when it is needed, shown once its page has loaded, and destroyed [`LINGER`] after it
//! was hidden.

use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::ipc;
use crate::state::{AppState, lock};

pub const SETTINGS: &str = "settings";
pub const WELCOME: &str = "welcome";
pub const BANNER: &str = "banner";
pub const PICKER: &str = "picker";

/// Logical size of the banner window (BannerView: 12 px padding around a card of up to ~140 px).
const BANNER_SIZE: (f64, f64) = (380.0, 170.0);
/// Gap between the banner and the work area's corner.
const BANNER_MARGIN: f64 = 8.0;
const PICKER_WIDTH: f64 = 620.0;
/// PickerView: 28 px rows plus padding, list padding and the tip row.
const PICKER_ROW: f64 = 28.0;
const PICKER_CHROME: f64 = 60.0;
const PICKER_MAX_ROWS: usize = 12;
/// How long a hidden window is kept: its page finishes saving, and reopening it is instant.
const LINGER: Duration = Duration::from_secs(10);

type Job = Box<dyn FnOnce(&AppHandle) + Send>;

/// An on-demand window (all but `welcome`).
pub enum View {
    /// What to do once the page listens to its events.
    Loading(Vec<Job>),
    Ready,
}

/// Runs `job` once the window's page is ready, creating the window first if needed.
fn with_view(
    app: &AppHandle,
    label: &'static str,
    create: fn(&AppHandle) -> tauri::Result<WebviewWindow>,
    job: impl FnOnce(&AppHandle) + Send + 'static,
) {
    let state = app.state::<AppState>();
    let mut views = lock(&state.views);
    match views.get_mut(label) {
        Some(View::Ready) => {
            drop(views);
            job(app);
        }
        Some(View::Loading(jobs)) => jobs.push(Box::new(job)),
        None => {
            views.insert(label, View::Loading(vec![Box::new(job)]));
            // Building pumps messages, which can come back here.
            drop(views);
            if let Err(e) = create(app) {
                crate::log::write(&format!("error {label} window: {e}"));
                lock(&state.views).remove(label);
            }
        }
    }
}

pub fn on_ready(app: &AppHandle, label: &str) {
    let state = app.state::<AppState>();
    let jobs = match lock(&state.views).get_mut(label) {
        Some(view) => std::mem::replace(view, View::Ready),
        None => return,
    };
    if let View::Loading(jobs) = jobs {
        jobs.into_iter().for_each(|job| job(app));
    }
}

/// Hides the window, and destroys it if it is still hidden after [`LINGER`].
pub fn hide(app: &AppHandle, label: &str) {
    let Some(w) = app.get_webview_window(label) else { return };
    let _ = w.hide();
    // macOS: the floating windows were turned into panels, which are kept.
    if cfg!(target_os = "macos") && label != SETTINGS {
        return;
    }
    let (app, label) = (app.clone(), label.to_owned());
    std::thread::spawn(move || {
        std::thread::sleep(LINGER);
        crate::on_main(&app, move |app| {
            let ready = matches!(lock(&app.state::<AppState>().views).get(label.as_str()), Some(View::Ready));
            if let Some(w) = app.get_webview_window(&label)
                && ready
                && !w.is_visible().unwrap_or(true)
            {
                let _ = w.destroy();
            }
        });
    });
}

pub fn on_destroyed(app: &AppHandle, label: &str) {
    let state = app.state::<AppState>();
    lock(&state.views).remove(label);
    // Its page may have been recording a hotkey and can no longer end that.
    if let Some(e) = state.engine.as_ref().filter(|_| label == SETTINGS) {
        e.stop_hotkey_recording();
    }
}

fn builder<'a>(app: &'a AppHandle, label: &'a str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::default()).title("Keygloss");
    match &crate::paths::dirs().cache {
        Some(dir) => b.data_directory(dir.clone()),
        None => b,
    }
}

/// Turns off WebView2's browser shortcuts (reload, print, find, back/forward, ...), its zoom
/// keys and its default context menu. Editing shortcuts (copy, paste, undo) keep working.
#[cfg(windows)]
fn lock_down(w: WebviewWindow) -> tauri::Result<WebviewWindow> {
    w.with_webview(|wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
        use windows_core::Interface;
        let Ok(settings) = wv.controller().CoreWebView2().and_then(|c| c.Settings()) else { return };
        let _ = settings.SetAreDefaultContextMenusEnabled(false);
        let _ = settings.SetIsZoomControlEnabled(false);
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings3>() {
            let _ = settings.SetAreBrowserAcceleratorKeysEnabled(false);
        }
    })?;
    Ok(w)
}

/// WKWebView has no browser shortcuts or zoom keys to turn off.
#[cfg(not(windows))]
fn lock_down(w: WebviewWindow) -> tauri::Result<WebviewWindow> {
    Ok(w)
}

#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(FloatingPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

/// Turns a floating window into a non-activating panel that floats over full-screen apps.
#[cfg(target_os = "macos")]
fn into_panel(w: WebviewWindow) -> tauri::Result<WebviewWindow> {
    use tauri_nspanel::{CollectionBehavior, PanelLevel, StyleMask, WebviewWindowExt};
    let panel = w.to_panel::<FloatingPanel<tauri::Wry>>()?;
    panel.set_level(PanelLevel::Status.value());
    panel.set_style_mask(StyleMask::empty().borderless().nonactivating_panel().value());
    panel.set_collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary().value());
    panel.set_hides_on_deactivate(false);
    Ok(w)
}

#[cfg(not(target_os = "macos"))]
fn into_panel(w: WebviewWindow) -> tauri::Result<WebviewWindow> {
    Ok(w)
}

/// Settings size for a screen `height` logical pixels tall: 680×680 on 1080p, the same share of
/// the height on taller screens (about 907 on 2K or 4K at 150 %), and at most 90 % of shorter ones.
fn settings_size(height: f64) -> (f64, f64) {
    let side = 680.0 * (height / 1080.0).max(1.0);
    (side, side.min(height * 0.9))
}

fn create_settings(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let height = app.primary_monitor().ok().flatten().map_or(1080.0, |m| m.size().height as f64 / m.scale_factor());
    let (w, h) = settings_size(height);
    builder(app, SETTINGS).inner_size(w, h).min_inner_size(680.0, 420.0).visible(false).center().build().and_then(lock_down)
}

/// A transparent, undecorated, topmost, non-activating, hidden window.
fn create_floating(app: &AppHandle, label: &str, (w, h): (f64, f64)) -> tauri::Result<WebviewWindow> {
    builder(app, label)
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        // macOS: the panel never becomes key, so every click is a first click.
        .accept_first_mouse(true)
        .build()
        .and_then(lock_down)
        .and_then(into_panel)
}

fn create_banner(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    create_floating(app, BANNER, BANNER_SIZE)
}

fn create_picker(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    create_floating(app, PICKER, (PICKER_WIDTH, PICKER_CHROME + PICKER_ROW * 9.0))
}

#[cfg(windows)]
fn hwnd(w: &WebviewWindow) -> isize {
    w.hwnd().map(|h| h.0 as isize).unwrap_or_default()
}

#[cfg(windows)]
fn picker_is_foreground(app: &AppHandle) -> bool {
    app.get_webview_window(PICKER).is_some_and(|w| hwnd(&w) == crate::os::shell::foreground_window())
}

fn show_and_focus(w: &WebviewWindow) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

pub fn open_settings(app: &AppHandle) {
    with_view(app, SETTINGS, create_settings, |app| {
        if let Some(w) = app.get_webview_window(SETTINGS) {
            show_and_focus(&w);
        }
    });
}

/// Settings on the pending update's notes.
pub fn open_update(app: &AppHandle) {
    open_settings(app);
    with_view(app, SETTINGS, create_settings, |app| {
        let _ = app.emit_to(SETTINGS, ipc::EVENT_SHOW_UPDATE, ());
    });
}

pub fn open_welcome(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(WELCOME) {
        show_and_focus(&w);
        return;
    }
    let built = builder(app, WELCOME)
        .inner_size(820.0, 460.0)
        .min_inner_size(720.0, 380.0)
        .maximizable(false)
        .center()
        .build()
        .and_then(lock_down);
    if let Err(e) = built {
        crate::log::write(&format!("error welcome window: {e}"));
    }
}

/// Physical rectangle of a window of logical size `w`×`h` on the primary monitor's work area;
/// `place` gets (work x, y, width, height) and returns the logical top-left offset in it.
fn on_primary(app: &AppHandle, w: f64, h: f64, place: impl Fn(f64, f64) -> (f64, f64)) -> Option<(i32, i32, i32, i32)> {
    let m = app.primary_monitor().ok()??;
    let s = m.scale_factor();
    let wa = m.work_area();
    let (dx, dy) = place(f64::from(wa.size.width) / s, f64::from(wa.size.height) / s);
    Some((
        wa.position.x + (dx * s).round() as i32,
        wa.position.y + (dy * s).round() as i32,
        (w * s).round() as i32,
        (h * s).round() as i32,
    ))
}

/// Shows a floating window at `rect` without activating it, then lets Tauri record it as
/// visible (a plain show of an already visible window changes nothing), so the view's own
/// `hide()` works.
#[cfg(windows)]
fn show_floating(app: &AppHandle, label: &str, rect: Option<(i32, i32, i32, i32)>) {
    let Some(w) = app.get_webview_window(label) else { return };
    let Some((x, y, width, height)) = rect else { return };
    crate::os::shell::show_no_activate(hwnd(&w), x, y, width, height);
    let _ = w.show();
}

/// Moves the panel to `rect` and brings it to the front without activating Keygloss.
#[cfg(target_os = "macos")]
fn show_floating(app: &AppHandle, label: &str, rect: Option<(i32, i32, i32, i32)>) {
    use tauri::{PhysicalPosition, PhysicalSize};
    use tauri_nspanel::ManagerExt;
    let (Some(w), Ok(panel)) = (app.get_webview_window(label), app.get_webview_panel(label)) else { return };
    let Some((x, y, width, height)) = rect else { return };
    let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    let _ = w.set_position(PhysicalPosition::new(x, y));
    panel.show();
}

/// Moves the window to `rect` and shows it. Under XWayland (`run`) it can be placed, and it
/// does not take focus (`focusable(false)`).
#[cfg(target_os = "linux")]
fn show_floating(app: &AppHandle, label: &str, rect: Option<(i32, i32, i32, i32)>) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let Some(w) = app.get_webview_window(label) else { return };
    let Some((x, y, width, height)) = rect else { return };
    let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    let _ = w.set_position(PhysicalPosition::new(x, y));
    let _ = w.show();
}

/// Sends the banner's page an event and shows it in the top-right corner of the primary
/// monitor's work area.
pub fn show_banner(app: &AppHandle, event: &'static str, payload: Value) {
    with_view(app, BANNER, create_banner, move |app| {
        let _ = app.emit_to(BANNER, event, payload);
        let (w, h) = BANNER_SIZE;
        let rect = on_primary(app, w, h, |aw, _| (aw - w - BANNER_MARGIN, BANNER_MARGIN));
        show_floating(app, BANNER, rect);
    });
}

/// Sized to `rows` entries, centred horizontally, centred on two thirds of the work area's height.
pub fn show_picker(app: &AppHandle, rows: usize, payload: Value) {
    #[cfg(windows)]
    if !picker_is_foreground(app) {
        app.state::<AppState>().set_picker_return_to(crate::os::shell::foreground_window());
    }
    with_view(app, PICKER, create_picker, move |app| {
        let _ = app.emit_to(PICKER, ipc::EVENT_SNIPPET_PICKER_OPEN, payload);
        let (w, h) = (PICKER_WIDTH, PICKER_CHROME + PICKER_ROW * rows.clamp(1, PICKER_MAX_ROWS) as f64);
        let rect = on_primary(app, w, h, |aw, ah| ((aw - w) / 2.0, (ah * 2.0 / 3.0 - h / 2.0).min(ah - h).max(0.0)));
        show_floating(app, PICKER, rect);
    });
}

pub fn hide_picker(app: &AppHandle) {
    if lock(&app.state::<AppState>().views).contains_key(PICKER) {
        with_view(app, PICKER, create_picker, |app| {
            let _ = app.emit_to(PICKER, ipc::EVENT_SNIPPET_PICKER_CLOSE, ());
            hide(app, PICKER);
        });
    }
}

/// Safety net for a click on a picker row: if the click activated the picker after all, hand
/// the focus back to the app the snippet is meant for before it is typed. (A macOS panel that
/// cannot become key never takes the focus.)
#[cfg(not(windows))]
pub fn release_picker_focus(app: &AppHandle) {
    hide_picker(app);
}

#[cfg(windows)]
pub fn release_picker_focus(app: &AppHandle) {
    let state = app.state::<AppState>();
    let activated = picker_is_foreground(app);
    hide_picker(app);
    let back = state.picker_return_to();
    if activated && back != 0 {
        crate::os::shell::set_foreground_window(back);
    }
}

#[cfg(test)]
mod tests {
    use super::settings_size;

    #[test]
    fn settings_size_follows_screen_height() {
        assert_eq!(settings_size(1080.0), (680.0, 680.0)); // 1080p at 100 %, 4K at 200 %
        let (w, h) = settings_size(1440.0); // 2K at 100 %, 4K at 150 %
        assert!((w - 906.7).abs() < 0.1 && w == h);
        assert_eq!(settings_size(2160.0), (1360.0, 1360.0)); // 4K at 100 %
        assert_eq!(settings_size(864.0), (680.0, 680.0)); // 1080p at 125 %
        assert_eq!(settings_size(720.0), (680.0, 648.0)); // 1080p at 150 %
    }
}
