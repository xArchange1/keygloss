// Commands and events shared with Rust. Mirror: src-tauri/src/ipc.rs and
// crates/keygloss-core/src/{settings,platform}.rs (kept in sync by hand).

import { invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** False in a plain browser (`pnpm dev` without Tauri): commands then fail soft, see below. */
export const inTauri = isTauri();

// ---- Core types (keygloss_core) ----

/** W3C `KeyboardEvent.code` value, e.g. "KeyA", "Pause", "AltRight" (Rust `KeyCode`). */
export type KeyCode = string;

export interface Modifiers {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  /** Windows key; Command on macOS. */
  meta: boolean;
}

export type Hotkey =
  /** Modifier-only chord, fires on release if nothing else was pressed. */
  | { mode: "combo"; mods: Modifiers }
  /** Two solo taps of a modifier within 300 ms; either side counts. */
  | { mode: "doubletap"; key: KeyCode }
  /** Solo tap of one specific modifier key (left/right distinct). */
  | { mode: "modkey"; key: KeyCode }
  /** A non-modifier key with optional modifiers. */
  | { mode: "key"; key: KeyCode; mods: Modifiers };

export type AppMode = "off" | "soft";
export type Theme = "system" | "light" | "dark";
export type UiLanguage = "ru" | "en";
export type Sound = "off" | "beep" | "whoosh" | "custom";
/** How the tray icon shows the current layout. */
export type TrayLayoutStyle = "flag" | "letters";
/** "beta" also gets pre-releases. */
export type UpdateChannel = "stable" | "beta";

export interface Settings {
  // Layout switching
  /** "ru", or "de" / "fr" / "es" (manual only); "" is RU↔EN, "auto" is resolved at startup. */
  layoutPair: string;
  autoEnabled: boolean;
  liveFixEnabled: boolean;
  /** Shortest word (in letters) the automatic fix touches; 1 = no limit. */
  autoMinLetters: number;
  inlineLiveFix: boolean;
  triggerSpace: boolean;
  triggerEnter: boolean;
  triggerTab: boolean;
  enterPreConvert: boolean;
  arrowsCancel: boolean;
  developerMode: boolean;
  dedupeChatter: boolean;
  groupConvert: boolean;
  learnOnUndoEnabled: boolean;
  learnOnSwitchEnabled: boolean;
  // Typo fixes
  typoFix: boolean;
  twoCapsFix: boolean;
  // Sound
  sound: Sound;
  /** 0..1 */
  soundVolume: number;
  /** Name of the file picked for "custom"; "" = none. */
  soundFile: string;
  // Hotkeys
  hotkey: Hotkey;
  caseChangeHotkey: Hotkey | null;
  plainPaste: boolean;
  plainPasteHotkey: Hotkey;
  snippetPickHotkey: Hotkey | null;
  // Pause
  pauseMinutes: number;
  /** Unix seconds; 0 = not paused. */
  pausedUntil: number;
  // Exceptions (app keys are lowercase exe names, e.g. "code.exe")
  ignoredWords: string[];
  forceSwapWords: string[];
  appExceptionModes: Record<string, AppMode>;
  /** exe name -> "en" | "ru" */
  appForcedLayouts: Record<string, string>;
  seededDefaultApps: string[];
  // Snippets
  snippetsEnabled: boolean;
  /** [trigger, expansion] */
  snippetsOrdered: [string, string][];
  snippetExpandSpace: boolean;
  snippetExpandEnter: boolean;
  snippetExpandTab: boolean;
  /** [name, text] */
  textSnippets: [string, string][];
  calculatorEnabled: boolean;
  // Learning state
  undoDeclinedWords: string[];
  undoStrikeCount: Record<string, number>;
  undoStrikeTime: Record<string, number>;
  switchDeclinedWords: string[];
  switchStrikeCount: Record<string, number>;
  switchStrikeTime: Record<string, number>;
  typoPersonalWords: Record<string, number>;
  // Layouts
  lastLayoutCyr: string;
  lastLayoutLat: string;
  // General
  language: UiLanguage;
  appTheme: Theme;
  /** The tray icon shows the current layout. */
  trayLayout: boolean;
  trayLayoutStyle: TrayLayoutStyle;
  // Updates
  updateCheckOnStartup: boolean;
  /** Install what the startup check finds without asking. */
  autoUpdate: boolean;
  updateChannel: UpdateChannel;
  /** Show the release notes on the first start after an update. */
  showWhatsNew: boolean;
  // History
  /** Automatic fixes are recorded in the history. */
  historyEnabled: boolean;
  /** Entries older than this many days are removed; 0 = keep. */
  historyKeepDays: number;
  // App state
  didInitialSetup: boolean;
  didShowWelcome: boolean;
  rescuedCount: number;
  /** App version of the last start. */
  lastSeenVersion: string;
}

export interface AppInfo {
  /** Lowercase exe name. */
  id: string;
  name: string;
}

// ---- IPC types (src-tauri/src/ipc.rs) ----

export interface EngineStatus {
  running: boolean;
  /** Unix seconds; null when not paused. */
  pausedUntil: number | null;
  autoEnabled: boolean;
  /** "en", "ru", ... or null if unknown. */
  layout: string | null;
  hookHealthy: boolean;
}

export type HotkeyTarget = "manual" | "caseChange" | "plainPaste" | "snippetPick";
export type HotkeyVerdict = "ok" | "warn" | "blocked";

export interface HotkeyCheck {
  verdict: HotkeyVerdict;
  /** i18n key for warn/blocked. */
  reason: string | null;
  conflictsWith: HotkeyTarget | null;
}

export interface AmbiguousPair {
  en: string;
  ru: string;
}

export interface LearnBanner {
  word: string;
}

export interface SwitchBanner {
  from: string;
  to: string;
}

export interface Toast {
  /** i18n key. */
  key: string;
  params: Record<string, string>;
}

/** One automatic fix (src-tauri/src/history.rs). */
export interface HistoryEntry {
  /** Unix seconds. */
  at: number;
  from: string;
  to: string;
}

export interface UpdateBanner {
  version: string;
}

/** The update found by the last check. */
export interface PendingUpdate {
  version: string;
  /** Release notes, see src/lib/releaseNotes.ts. */
  notes: string | null;
}

export interface SnippetPickerOpen {
  /** [name, text] */
  snippets: [string, string][];
}

/** The pair's language besides English: "ru" (with automatic correction), "de", "fr" or "es". */
export const pairLang = (s: Settings) => (["de", "fr", "es"].includes(s.layoutPair) ? s.layoutPair : "ru");

// ---- Browser fallback (dev only: no Tauri, settings live in memory) ----

const NO_MODS: Modifiers = { ctrl: false, alt: false, shift: false, meta: false };
let memSettings: Settings = {
  layoutPair: "", autoEnabled: true, liveFixEnabled: true, autoMinLetters: 1, inlineLiveFix: true, triggerSpace: true,
  triggerEnter: true, triggerTab: false, enterPreConvert: true, arrowsCancel: true,
  developerMode: false, dedupeChatter: false, groupConvert: true, learnOnUndoEnabled: true, learnOnSwitchEnabled: true,
  typoFix: true, twoCapsFix: true, sound: "beep", soundVolume: 0.6, soundFile: "",
  hotkey: { mode: "doubletap", key: "ShiftLeft" }, caseChangeHotkey: null, plainPaste: false,
  plainPasteHotkey: { mode: "key", key: "KeyV", mods: { ...NO_MODS, ctrl: true, shift: true } },
  snippetPickHotkey: null, pauseMinutes: 15, pausedUntil: 0, ignoredWords: ["вк", "тг", "vk"],
  forceSwapWords: [], appExceptionModes: {}, appForcedLayouts: {},
  seededDefaultApps: [], snippetsEnabled: true, snippetsOrdered: [], snippetExpandSpace: false, snippetExpandEnter: false,
  snippetExpandTab: true, textSnippets: [], calculatorEnabled: false, undoDeclinedWords: [], undoStrikeCount: {},
  undoStrikeTime: {}, switchDeclinedWords: [], switchStrikeCount: {}, switchStrikeTime: {}, typoPersonalWords: {}, lastLayoutCyr: "", lastLayoutLat: "",
  language: "en", appTheme: "system", trayLayout: false, trayLayoutStyle: "flag", didInitialSetup: false, didShowWelcome: false, rescuedCount: 0,
  updateCheckOnStartup: true, autoUpdate: false, updateChannel: "stable",
  showWhatsNew: true, historyEnabled: false, historyKeepDays: 0, lastSeenVersion: "",
};

function browserInvoke(cmd: string, args?: Record<string, unknown>): unknown {
  switch (cmd) {
    case "get_settings": return memSettings;
    case "update_settings": return (memSettings = { ...memSettings, ...(args!.patch as object) });
    case "get_engine_status":
      return { running: false, pausedUntil: null, autoEnabled: memSettings.autoEnabled, layout: null, hookHealthy: false };
    case "check_hotkey": return { verdict: "ok", reason: null, conflictsWith: null };
    case "list_apps": return [{ id: "notepad.exe", name: "Notepad" }];
    case "swap_layout": return args!.words;
    case "get_ambiguous_pairs": return [{ en: "yt", ru: "не" }, { en: "vs", ru: "мы" }];
    case "get_launch_at_login": return false;
    case "set_launch_at_login": return args!.enabled;
    case "app_version": return "dev";
    case "check_for_update": case "pending_update": case "clear_history": return null;
    case "take_whats_new": return false;
    case "get_history": return [{ at: Date.now() / 1000 - 60, from: "ghbdtn", to: "привет" }, { at: Date.now() / 1000 - 3600, from: "vbh", to: "мир" }];
  }
}

function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return inTauri ? tauriInvoke<T>(cmd, args) : Promise.resolve(browserInvoke(cmd, args) as T);
}

// ---- Commands ----

export const getSettings = () => invoke<Settings>("get_settings");
/** Shallow merge; returns the full updated settings. */
export const updateSettings = (patch: Partial<Settings>) =>
  invoke<Settings>("update_settings", { patch });
export const getEngineStatus = () => invoke<EngineStatus>("get_engine_status");
export const pause = (minutes: number) => invoke<EngineStatus>("pause", { minutes });
export const resume = () => invoke<EngineStatus>("resume");
/** Start/stop run one after another: concurrent invokes can arrive out of order (StrictMode's
 * start, stop, start once came in as start, start, stop and left recording off). */
let recording = Promise.resolve();
const queueRecording = (cmd: string) => (recording = recording.catch(() => {}).then(() => invoke<void>(cmd)));
export const startHotkeyRecording = () => queueRecording("start_hotkey_recording");
export const stopHotkeyRecording = () => queueRecording("stop_hotkey_recording");
export const checkHotkey = (target: HotkeyTarget, hotkey: Hotkey) =>
  invoke<HotkeyCheck>("check_hotkey", { target, hotkey });
export const listApps = () => invoke<AppInfo[]>("list_apps");
/** Opens a file dialog; the picked app joins the exceptions, switched off. */
export const chooseApp = () => invoke<void>("choose_app");
export const getAmbiguousPairs = () => invoke<AmbiguousPair[]>("get_ambiguous_pairs");
/** Each word as typed in the other layout ("ghbdtn" ↔ "привет"). */
export const swapLayout = (words: string[]) => invoke<string[]>("swap_layout", { words });
export const answerLearnBanner = (word: string, keep: boolean) =>
  invoke<void>("answer_learn_banner", { word, keep });
/** `add` puts `word` (the switched-to form) into "Always switch"; otherwise it is never asked about again. */
export const answerSwitchBanner = (word: string, add: boolean) =>
  invoke<void>("answer_switch_banner", { word, add });
/** The switch banner timed out unanswered. */
export const dismissSwitchBanner = (word: string) => invoke<void>("dismiss_switch_banner", { word });
/** 0-based index into the picker entries. */
export const snippetPickerChoose = (index: number) =>
  invoke<void>("snippet_picker_choose", { index });
export const snippetPickerClose = () => invoke<void>("snippet_picker_close");
export const getLaunchAtLogin = () => invoke<boolean>("get_launch_at_login");
export const setLaunchAtLogin = (enabled: boolean) =>
  invoke<boolean>("set_launch_at_login", { enabled });
export const previewSound = (sound: Sound, volume: number) =>
  invoke<void>("preview_sound", { sound, volume });
/** Opens a file dialog; a picked file becomes the custom sound. False = cancelled; rejects on a file that is not audio. */
export const chooseSoundFile = () => invoke<boolean>("choose_sound_file");
export const appVersion = () => invoke<string>("app_version");
/** Asks GitHub for a newer release on the chosen channel: its version, or null. */
export const checkForUpdate = () => invoke<string | null>("check_for_update");
/** Version found by the last check (the startup one too), or null. */
export const pendingUpdate = () => invoke<PendingUpdate | null>("pending_update");
/** True once after an update with `showWhatsNew` on: show the release notes. */
export const takeWhatsNew = () => invoke<boolean>("take_whats_new");
/** Downloads and installs the update found by the last check; the app restarts. */
export const installUpdate = () => invoke<void>("install_update");
/** Opens Settings on the pending update's notes (`show-update`). */
export const openUpdate = () => invoke<void>("open_update");
/** Opens the GitHub bug form (`bug`) or feature form in the browser, prefilled with the app version, the OS version and (bug form) the newest log lines. */
export const reportIssue = (bug: boolean) => invoke<void>("report_issue", { bug });
/** Shows the folder with `settings.json` in Explorer (Finder on macOS). */
export const openSettingsFolder = () => invoke<void>("open_settings_folder");
/** Shows the folder with the log files in Explorer (Finder on macOS). */
export const openLogs = () => invoke<void>("open_logs");
/** Opens the Sponsor section of the README in the browser. */
export const openSponsor = () => invoke<void>("open_sponsor");
/** macOS: opens System Settings at Privacy & Security > Accessibility. */
export const openAccessibilitySettings = () => invoke<void>("open_accessibility_settings");
/** Running on macOS (the hook there needs the Accessibility permission; shortcuts use Command). */
export const IS_MAC = navigator.userAgent.includes("Mac");
/** Running on Linux (the hook needs access to the input devices). */
export const IS_LINUX = navigator.userAgent.includes("Linux");
/** Updates are downloaded by hand from the release page: Linux and the portable Windows copy. */
export const MANUAL_UPDATES = IS_LINUX || "__KG_PORTABLE__" in window;
/** Automatic fixes, newest first. Stored on this computer only. */
export const getHistory = () => invoke<HistoryEntry[]>("get_history");
export const clearHistory = () => invoke<void>("clear_history");
/** Writes a page error to the log file. */
export const logError = (message: string) => invoke<void>("log_error", { message });

// Added by the frontend phase; the Rust side must implement these (see the phase report).
/** Shows (creating if needed) and focuses the settings window. */
export const openSettings = () => invoke<void>("open_settings");
/** Shows (creating if needed) and focuses the welcome window. */
export const openWelcome = () => invoke<void>("open_welcome");
/** The learn banner timed out unanswered: reset the strike count, do not decline the word. */
export const dismissLearnBanner = (word: string) => invoke<void>("dismiss_learn_banner", { word });

// ---- Events ----

interface EventPayloads {
  "settings-changed": Settings;
  "engine-status": EngineStatus;
  "hotkey-captured": Hotkey;
  "learn-banner": LearnBanner;
  "switch-banner": SwitchBanner;
  toast: Toast;
  "update-banner": UpdateBanner;
  "show-update": null;
  "snippet-picker-open": SnippetPickerOpen;
  "snippet-picker-close": null;
  /** Newest first. */
  "history-changed": HistoryEntry[];
}

export type EventName = keyof EventPayloads;

const browserListeners = new Map<string, Set<(p: unknown) => void>>();

export function on<E extends EventName>(
  event: E,
  handler: (payload: EventPayloads[E]) => void,
): Promise<UnlistenFn> {
  if (inTauri) return listen<EventPayloads[E]>(event, (e) => handler(e.payload));
  const set = browserListeners.get(event) ?? new Set();
  browserListeners.set(event, set);
  set.add(handler as (p: unknown) => void);
  return Promise.resolve(() => set.delete(handler as (p: unknown) => void));
}

/** For an effect: tells the backend once the page's `on` subscriptions work, so that it sends the
 * events that wait for them and shows the window. Returns the cleanup. */
export function whenListening(subs: Promise<UnlistenFn>[]): () => void {
  let live = true;
  Promise.all(subs).then(() => { if (live) return invoke<void>("view_ready"); }).catch(console.error);
  return () => {
    live = false;
    subs.forEach((u) => u.then((f) => f()));
  };
}

// Dev only: `__kgEmit("toast", {...})` in the browser console fakes a backend event.
if (!inTauri && import.meta.env.DEV) {
  (window as unknown as Record<string, unknown>).__kgEmit = (event: string, payload: unknown) =>
    browserListeners.get(event)?.forEach((h) => h(payload));
}
