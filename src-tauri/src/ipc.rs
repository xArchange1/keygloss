//! Commands and events shared with the frontend. Mirror: `src/lib/ipc.ts` (kept in sync by hand).
//! Payload types are the core's where they serialize as ipc.ts expects.

use keygloss_core::data;
use keygloss_core::keymap::Keymap;
use keygloss_core::pair::{RU_EN, Side};
use keygloss_core::engine::{EngineEvent, EngineStatus, HotkeyCheck, HotkeyTarget, check_hotkey as core_check_hotkey};
use keygloss_core::platform::{AppId, AppInfo};
use keygloss_core::settings::{AppMode, Hotkey, Settings, Sound};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;

use crate::state::{AppState, idle_status, merge, unix_now};
use crate::{history, log, report, sound, update, windows};

// ---- Event names ----

/// Payload: [`Settings`].
pub const EVENT_SETTINGS_CHANGED: &str = "settings-changed";
/// Payload: [`EngineStatus`].
pub const EVENT_ENGINE_STATUS: &str = "engine-status";
/// Payload: [`Hotkey`].
pub const EVENT_HOTKEY_CAPTURED: &str = "hotkey-captured";
/// Payload: `{ word }`.
pub const EVENT_LEARN_BANNER: &str = "learn-banner";
pub const EVENT_SWITCH_BANNER: &str = "switch-banner";
/// Payload: [`keygloss_core::engine::Toast`].
pub const EVENT_TOAST: &str = "toast";
/// Payload: `{ snippets: [name, text][] }`.
pub const EVENT_SNIPPET_PICKER_OPEN: &str = "snippet-picker-open";
/// Payload: null.
pub const EVENT_SNIPPET_PICKER_CLOSE: &str = "snippet-picker-close";
/// Payload: `{ version }`. The startup or tray check found an update (and does not install it on its own).
pub const EVENT_UPDATE_BANNER: &str = "update-banner";
/// Payload: null. Settings shows the pending update's notes and install button.
pub const EVENT_SHOW_UPDATE: &str = "show-update";
/// Payload: [`history::Entry`] list, newest first.
pub const EVENT_HISTORY_CHANGED: &str = "history-changed";

/// One "who wins" pair.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AmbiguousPair {
    pub en: String,
    pub ru: String,
}

/// The UI event for an engine event: name and JSON payload (`None` for `PlaySound`).
/// `toast.pausedUntil` gets the `time` parameter (local "HH:mm") its string expects.
pub fn ui_event(ev: &EngineEvent, time: impl Fn(f64) -> String) -> Option<(&'static str, Value)> {
    Some(match ev {
        EngineEvent::SettingsChanged(s) => (EVENT_SETTINGS_CHANGED, v(&**s)),
        EngineEvent::StatusChanged(s) => (EVENT_ENGINE_STATUS, v(s)),
        EngineEvent::Toast(t) => {
            let mut t = t.clone();
            if let Some(until) = t.params.get("until").and_then(|u| u.parse::<f64>().ok()) {
                t.params.insert("time".into(), time(until));
            }
            (EVENT_TOAST, v(&t))
        }
        EngineEvent::LearnBanner { word } => (EVENT_LEARN_BANNER, json!({ "word": word })),
        EngineEvent::SwitchBanner { from, to } => (EVENT_SWITCH_BANNER, json!({ "from": from, "to": to })),
        EngineEvent::SnippetPickerOpen { snippets } => (EVENT_SNIPPET_PICKER_OPEN, json!({ "snippets": snippets })),
        EngineEvent::SnippetPickerClose => (EVENT_SNIPPET_PICKER_CLOSE, Value::Null),
        EngineEvent::HotkeyCaptured(h) => (EVENT_HOTKEY_CAPTURED, v(h)),
        EngineEvent::PlaySound { .. } | EngineEvent::Log(_) | EngineEvent::Converted { .. } => return None,
    })
}

fn v<T: Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or_default()
}

// ---- Commands ----

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

/// Shallow-merges `patch` (a partial settings object) and returns the result.
#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<AppState>, patch: Value) -> Result<Settings, String> {
    // Keys only: the values can hold words.
    if let Value::Object(patch) = &patch {
        log::write(&format!("settings changed: {}", patch.keys().map(String::as_str).collect::<Vec<_>>().join(" ")));
    }
    match &state.engine {
        Some(e) => e.update_settings(patch),
        None => {
            let new = merge(&state.settings(), patch)?;
            let s = state.edit_fallback(|s| *s = new);
            crate::publish_fallback(&app, &s);
            Ok(s)
        }
    }
}

#[tauri::command]
pub fn get_engine_status(state: State<AppState>) -> EngineStatus {
    state.status()
}

#[tauri::command]
pub fn pause(app: AppHandle, state: State<AppState>, minutes: u32) -> EngineStatus {
    match &state.engine {
        Some(e) => e.pause(minutes),
        None => {
            let s = state.edit_fallback(|s| {
                s.pause_minutes = minutes;
                s.paused_until = unix_now() + f64::from(minutes) * 60.0;
            });
            crate::publish_fallback(&app, &s);
            idle_status(&s)
        }
    }
}

#[tauri::command]
pub fn resume(app: AppHandle, state: State<AppState>) -> EngineStatus {
    match &state.engine {
        Some(e) => e.resume(),
        None => {
            let s = state.edit_fallback(|s| s.paused_until = 0.0);
            crate::publish_fallback(&app, &s);
            idle_status(&s)
        }
    }
}

#[tauri::command]
pub fn start_hotkey_recording(state: State<AppState>) {
    if let Some(e) = &state.engine {
        e.start_hotkey_recording();
    }
}

#[tauri::command]
pub fn stop_hotkey_recording(state: State<AppState>) {
    if let Some(e) = &state.engine {
        e.stop_hotkey_recording();
    }
}

#[tauri::command]
pub fn check_hotkey(state: State<AppState>, target: HotkeyTarget, hotkey: Hotkey) -> HotkeyCheck {
    match &state.engine {
        Some(e) => e.check_hotkey(target, &hotkey),
        None => core_check_hotkey(target, &hotkey, &state.settings()),
    }
}

/// Apps with a visible window, for the per-app exceptions picker (without Keygloss itself).
#[tauri::command]
pub async fn list_apps() -> Vec<AppInfo> {
    use keygloss_core::platform::ForegroundApp;
    let own = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| AppId::from_exe(&n.to_string_lossy())));
    let mut apps = crate::os::OsForegroundApp.running_apps();
    apps.retain(|a| Some(&a.id) != own.as_ref());
    apps
}

/// Asks for an app's executable (an `.app` on macOS) and adds the app to the exceptions as off.
/// An app that is already there keeps its mode.
#[tauri::command]
pub async fn choose_app(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let dialog = rfd::FileDialog::new().add_filter("APP", &["app"]).set_directory("/Applications");
    #[cfg(not(target_os = "macos"))]
    let dialog = rfd::FileDialog::new().add_filter("EXE", &["exe"]);
    let Some(picked) = dialog.set_parent(&window).pick_file() else { return Ok(()) };
    #[cfg(target_os = "macos")]
    let id = keygloss_macos::bundle_app_id(&picked).ok_or("no bundle id")?;
    #[cfg(not(target_os = "macos"))]
    let id = AppId::from_exe(&picked.file_name().unwrap_or_default().to_string_lossy());
    let mut modes = app.state::<AppState>().settings().app_exception_modes;
    modes.entry(id.0).or_insert(AppMode::Off);
    update_settings(app.clone(), app.state(), json!({ "appExceptionModes": modes }))?;
    Ok(())
}

#[tauri::command]
pub async fn get_ambiguous_pairs() -> Vec<AmbiguousPair> {
    data::warm_up()
        .extra
        .ambiguous_pairs
        .iter()
        .map(|p| AmbiguousPair { en: p.latin.clone(), ru: p.alt.clone() })
        .collect()
}

/// Each word as typed in the other layout (`ghbdtn` ↔ `привет`), for the "Dismissed" list.
#[tauri::command]
pub fn swap_layout(words: Vec<String>) -> Vec<String> {
    let keymap = Keymap::fallback(&RU_EN);
    words.iter().map(|w| keymap.convert(w, if RU_EN.has_alt(w) { Side::Latin } else { Side::Alt })).collect()
}

/// `keep` adds the word to "Never switch", otherwise it is declined.
#[tauri::command]
pub fn answer_learn_banner(state: State<AppState>, word: String, keep: bool) {
    if let Some(e) = &state.engine {
        e.answer_learn_banner(&word, keep);
    }
}

/// The learn banner timed out unanswered.
#[tauri::command]
pub fn dismiss_learn_banner(state: State<AppState>, word: String) {
    if let Some(e) = &state.engine {
        e.dismiss_learn_banner(&word);
    }
}

/// `add` puts the word into "Always switch", otherwise it is declined.
#[tauri::command]
pub fn answer_switch_banner(state: State<AppState>, word: String, add: bool) {
    if let Some(e) = &state.engine {
        e.answer_switch_banner(&word, add);
    }
}

/// The switch banner timed out unanswered.
#[tauri::command]
pub fn dismiss_switch_banner(state: State<AppState>, word: String) {
    if let Some(e) = &state.engine {
        e.dismiss_switch_banner(&word);
    }
}

/// Inserts picker entry `index` (0-based) and closes the picker.
#[tauri::command]
pub fn snippet_picker_choose(app: AppHandle, state: State<AppState>, index: usize) {
    windows::release_picker_focus(&app);
    if let Some(e) = &state.engine {
        e.snippet_picker_choose(index);
    }
}

#[tauri::command]
pub fn snippet_picker_close(app: AppHandle, state: State<AppState>) {
    match &state.engine {
        Some(e) => e.snippet_picker_close(),
        None => windows::hide_picker(&app),
    }
}

#[tauri::command]
pub fn get_launch_at_login(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let al = app.autolaunch();
    if enabled { al.enable() } else { al.disable() }.map_err(|e| e.to_string())?;
    al.is_enabled().map_err(|e| e.to_string())
}

/// Plays a sound at a volume: the settings page previews a choice with it.
#[tauri::command]
pub fn preview_sound(sound: Sound, volume: f64) {
    sound::play(sound, volume);
}

/// Asks for an audio file, keeps a copy of it as the custom sound, then selects and plays it.
/// `Ok(false)`: cancelled. `Err`: the file is not audio Keygloss can play.
#[tauri::command]
pub async fn choose_sound_file(app: AppHandle, window: WebviewWindow) -> Result<bool, String> {
    let dialog = rfd::FileDialog::new().add_filter("WAV, MP3", &["wav", "mp3"]).set_parent(&window);
    let Some(picked) = dialog.pick_file() else { return Ok(false) };
    sound::decode(&picked).ok_or("not audio")?;
    let copy = sound::custom_file();
    let _ = std::fs::create_dir_all(crate::paths::dirs().data.as_path());
    std::fs::copy(&picked, copy).map_err(|e| e.to_string())?;
    let name = picked.file_name().unwrap_or_default().to_string_lossy();
    let s = update_settings(app.clone(), app.state(), json!({ "sound": "custom", "soundFile": name }))?;
    sound::play(s.sound, s.sound_volume);
    Ok(true)
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Asks GitHub for a newer release on the chosen channel. `Some(version)`: one is ready to install.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<String>, String> {
    update::check(&app).await
}

/// The update found by the last check.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PendingUpdate {
    pub version: String,
    /// The release's notes (`scripts/release-notes.ts`).
    pub notes: Option<String>,
}

/// Update found by the last check, if any.
#[tauri::command]
pub fn pending_update(state: State<AppState>) -> Option<PendingUpdate> {
    state.pending_update().map(|u| PendingUpdate { version: u.version, notes: u.body })
}

/// The update banner's "What's new": Settings shows the pending update's notes.
/// Async for the same reason as [`open_welcome`].
#[tauri::command]
pub async fn open_update(app: AppHandle) {
    crate::on_main(&app, windows::open_update);
}

/// True once after an update with "show what's new" on: Settings then shows the release notes.
#[tauri::command]
pub fn take_whats_new(state: State<AppState>) -> bool {
    state.whats_new.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// Downloads and runs the installer of the update found by the last check; the app restarts.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

/// Opens the GitHub bug form (`bug`) or feature form in the browser, with the app version, the
/// OS version and (bug form) the newest log lines filled in.
#[tauri::command]
pub fn report_issue(app: AppHandle, bug: bool) -> Result<(), String> {
    let version = app.package_info().version.to_string();
    let url = report::url(bug, &version, &crate::os::shell::os_version(), &log::read());
    log::write(&format!("report issue bug={bug} url_len={}", url.len()));
    crate::os::shell::open(&url).then_some(()).ok_or("could not open the browser".into())
}

/// Opens the Sponsor section of the README in the browser.
#[tauri::command]
pub fn open_sponsor() -> Result<(), String> {
    crate::os::shell::open("https://github.com/xArchange1/keygloss#sponsor").then_some(()).ok_or("could not open the browser".into())
}

/// macOS: opens System Settings at Privacy & Security > Accessibility, which the keyboard hook needs.
#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return crate::os::shell::open_accessibility_settings().then_some(()).ok_or("could not open System Settings".into());
    #[cfg(not(target_os = "macos"))]
    Err("macOS only".into())
}

/// Shows the folder with `settings.json` in Explorer (Finder on macOS).
#[tauri::command]
pub fn open_settings_folder() -> Result<(), String> {
    let dir = &crate::paths::dirs().config;
    let _ = std::fs::create_dir_all(dir);
    crate::os::shell::open(&dir.to_string_lossy()).then_some(()).ok_or("could not open the folder".into())
}

/// Shows the folder with the log files in Explorer (Finder on macOS).
#[tauri::command]
pub fn open_logs() -> Result<(), String> {
    let dir = log::dir().ok_or("no log dir")?;
    crate::os::shell::open(&dir.to_string_lossy()).then_some(()).ok_or("could not open the folder".into())
}

/// An error a page caught (uncaught exception or promise rejection).
#[tauri::command]
pub fn log_error(window: WebviewWindow, message: String) {
    let message: String = message.chars().take(500).collect();
    log::write(&format!("error ui[{}] {message}", window.label()));
}

/// Async for the same reason as [`open_welcome`].
#[tauri::command]
pub async fn open_settings(app: AppHandle) {
    crate::on_main(&app, windows::open_settings);
}

/// The page listens to its events: it gets the ones sent while it loaded, and is shown.
#[tauri::command]
pub fn view_ready(app: AppHandle, window: WebviewWindow) {
    windows::on_ready(&app, window.label());
}

/// Async on purpose: building a window inside a synchronous command deadlocks WebView2.
#[tauri::command]
pub async fn open_welcome(app: AppHandle) {
    windows::open_welcome(&app);
}

/// Automatic fixes, newest first.
#[tauri::command]
pub fn get_history(state: State<AppState>) -> Vec<history::Entry> {
    history::load(&state.history, state.settings().history_keep_days)
}

#[tauri::command]
pub fn clear_history(state: State<AppState>) {
    history::clear(&state.history);
}

#[cfg(test)]
mod tests {
    use super::*;
    use keygloss_core::engine::{HotkeyVerdict, Toast};
    use keygloss_core::platform::{KeyCode, Modifiers};
    use std::collections::BTreeMap;

    fn keys(v: &Value) -> Vec<&str> {
        let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        k.sort();
        k
    }

    #[test]
    fn engine_status_shape() {
        let st = EngineStatus { running: true, paused_until: None, auto_enabled: true, layout: Some("ru".into()), hook_healthy: true };
        let (name, v) = ui_event(&EngineEvent::StatusChanged(st), |_| unreachable!()).unwrap();
        assert_eq!(name, "engine-status");
        assert_eq!(v, json!({ "running": true, "pausedUntil": null, "autoEnabled": true, "layout": "ru", "hookHealthy": true }));
    }

    #[test]
    fn toast_shape_and_paused_until_time() {
        let t = Toast { key: "toast.pausedUntil".into(), params: BTreeMap::from([("until".into(), "1800000000".into())]) };
        let (name, v) = ui_event(&EngineEvent::Toast(t), |u| format!("{u}!")).unwrap();
        assert_eq!(name, "toast");
        assert_eq!(v, json!({ "key": "toast.pausedUntil", "params": { "until": "1800000000", "time": "1800000000!" } }));
        let t = Toast { key: "toast.resumed".into(), params: BTreeMap::new() };
        assert_eq!(ui_event(&EngineEvent::Toast(t), |_| unreachable!()).unwrap().1, json!({ "key": "toast.resumed", "params": {} }));
    }

    #[test]
    fn other_event_shapes() {
        let none = |_: f64| String::new();
        let ev = |e: EngineEvent| ui_event(&e, none).unwrap();
        assert_eq!(ev(EngineEvent::LearnBanner { word: "ok".into() }), ("learn-banner", json!({ "word": "ok" })));
        assert_eq!(
            ev(EngineEvent::SwitchBanner { from: "vs".into(), to: "мы".into() }),
            ("switch-banner", json!({ "from": "vs", "to": "мы" }))
        );
        assert_eq!(
            ev(EngineEvent::SnippetPickerOpen { snippets: vec![("a".into(), "b".into())] }),
            ("snippet-picker-open", json!({ "snippets": [["a", "b"]] }))
        );
        assert_eq!(ev(EngineEvent::SnippetPickerClose), ("snippet-picker-close", Value::Null));
        assert_eq!(
            ev(EngineEvent::HotkeyCaptured(Hotkey::ModKey { key: KeyCode::AltRight })),
            ("hotkey-captured", json!({ "mode": "modkey", "key": "AltRight" }))
        );
        let (name, v) = ev(EngineEvent::SettingsChanged(Box::default()));
        assert_eq!(name, "settings-changed");
        assert_eq!(v, serde_json::to_value(Settings::default()).unwrap());
        assert!(ui_event(&EngineEvent::PlaySound { sound: Sound::Beep, volume: 0.5 }, none).is_none());
    }

    #[test]
    fn command_type_shapes() {
        let c = HotkeyCheck { verdict: HotkeyVerdict::Blocked, reason: None, conflicts_with: Some(HotkeyTarget::CaseChange) };
        assert_eq!(serde_json::to_value(c).unwrap(), json!({ "verdict": "blocked", "reason": null, "conflictsWith": "caseChange" }));
        for (t, s) in [(HotkeyTarget::Manual, "manual"), (HotkeyTarget::PlainPaste, "plainPaste"), (HotkeyTarget::SnippetPick, "snippetPick")] {
            assert_eq!(serde_json::from_value::<HotkeyTarget>(json!(s)).unwrap(), t);
        }
        let app = AppInfo { id: AppId::from_exe("Notepad.exe"), name: "Notepad".into() };
        assert_eq!(serde_json::to_value(app).unwrap(), json!({ "id": "notepad.exe", "name": "Notepad" }));
        let u = PendingUpdate { version: "0.2.0".into(), notes: None };
        assert_eq!(serde_json::to_value(u).unwrap(), json!({ "version": "0.2.0", "notes": null }));
        let p = AmbiguousPair { en: "yt".into(), ru: "не".into() };
        assert_eq!(serde_json::to_value(p).unwrap(), json!({ "en": "yt", "ru": "не" }));
        let hk: Hotkey = serde_json::from_value(json!({ "mode": "combo", "mods": { "ctrl": true, "alt": false, "shift": true, "meta": false } })).unwrap();
        assert_eq!(hk, Hotkey::Combo { mods: Modifiers { ctrl: true, shift: true, ..Modifiers::NONE } });
    }

    #[test]
    fn settings_keys_match_ipc_ts() {
        let v = serde_json::to_value(Settings::default()).unwrap();
        let ts = include_str!("../../src/lib/ipc.ts");
        let body = ts.split_once("export interface Settings {").unwrap().1.split_once("\n}").unwrap().0;
        let mut ts: Vec<&str> = body
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with(['/', '*']))
            .filter_map(|l| Some(l.split_once(':')?.0))
            .collect();
        ts.sort();
        assert_eq!(keys(&v), ts);
    }

    #[test]
    fn swap_layout_goes_both_ways() {
        assert_eq!(swap_layout(vec!["ghbdtn".into(), "мы".into()]), vec!["привет".to_string(), "vs".to_string()]);
    }

    #[test]
    fn ambiguous_pairs_come_from_the_core_data() {
        let pairs = tauri::async_runtime::block_on(get_ambiguous_pairs());
        assert_eq!(pairs.len(), 48);
        assert_eq!(pairs[0], AmbiguousPair { en: "yt".into(), ru: "не".into() });
    }
}
