export type DateFormat = "relative" | "absolute";
export type Theme = "dark" | "light" | "bright";
export type TerminalApp = "Terminal" | "iTerm";

export const THEMES: { value: Theme; label: string; description: string }[] = [
  { value: "dark", label: "Night", description: "True black, lit by one lamp" },
  { value: "light", label: "Day", description: "Soft paper" },
  { value: "bright", label: "Bright", description: "Pure white, the most contrast" },
];

interface Preferences {
  dateFormat: DateFormat;
  // Which side panels are hidden. Both hidden is the full-screen chat.
  railHidden: boolean;
  listHidden: boolean;
  theme: Theme;
  hasSeenWelcome: boolean;
  // Where Resume opens a session.
  terminalApp: TerminalApp;
  // Set while every new session is saved: when that was turned on, so older ones are left alone.
  autoSaveSince: number | null;
  // Sessions whose saved copy you removed, so saving every new session doesn't bring them back.
  autoSaveSkips: string[];
}

const STORAGE_KEY = "claude-sessions-prefs";
const defaults: Preferences = {
  dateFormat: "relative",
  railHidden: false,
  listHidden: false,
  theme: "dark",
  hasSeenWelcome: false,
  terminalApp: "Terminal",
  autoSaveSince: null,
  autoSaveSkips: [],
};

function load(): Preferences {
  if (typeof localStorage === "undefined") return { ...defaults };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...defaults };
    return { ...defaults, ...JSON.parse(raw) };
  } catch {
    return { ...defaults };
  }
}

export const preferences = $state<Preferences>(load());

// Reflect the chosen theme onto <html data-theme> so the CSS token overrides apply.
export function applyTheme(theme: Theme) {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = theme;
  }
}

// Apply immediately on load so there's no flash of the default theme.
applyTheme(preferences.theme);

export function setTheme(value: Theme) {
  preferences.theme = value;
  applyTheme(value);
  persistPreferences();
}

export function setDateFormat(value: DateFormat) {
  preferences.dateFormat = value;
  persistPreferences();
}

export function setPanels(railHidden: boolean, listHidden: boolean) {
  preferences.railHidden = railHidden;
  preferences.listHidden = listHidden;
  persistPreferences();
}

export function setTerminalApp(value: TerminalApp) {
  preferences.terminalApp = value;
  persistPreferences();
}

export function setAutoSave(enabled: boolean) {
  preferences.autoSaveSince = enabled ? Date.now() : null;
  persistPreferences();
}

export function skipAutoSave(sessionId: string) {
  if (preferences.autoSaveSkips.includes(sessionId)) return;
  preferences.autoSaveSkips = [...preferences.autoSaveSkips, sessionId];
  persistPreferences();
}

export function dismissWelcome() {
  preferences.hasSeenWelcome = true;
  persistPreferences();
}

export function persistPreferences() {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
  } catch {
    // localStorage can throw in private mode — preferences just won't persist
  }
}

// What the Resume button says for a session.
export function resumeLabel(session: { chatgpt_url?: string | null }): string {
  return session.chatgpt_url ? "Continue in ChatGPT" : `Resume in ${preferences.terminalApp}`;
}
