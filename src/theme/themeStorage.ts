export const THEME_STORAGE_KEY = "exo.theme";
export const REDUCED_MOTION_KEY = "exo.reducedMotion";

export type ThemePreset = "inner-quiet" | "light" | "midnight" | "dawn";

const PRESETS: readonly ThemePreset[] = ["inner-quiet", "light", "midnight", "dawn"];

export function readStoredTheme(): ThemePreset {
  try {
    const v = localStorage.getItem(THEME_STORAGE_KEY);
    if (v && (PRESETS as readonly string[]).includes(v)) return v as ThemePreset;
  } catch {
    /* ignore */
  }
  return "inner-quiet";
}

export function writeStoredTheme(preset: ThemePreset): void {
  try {
    localStorage.setItem(THEME_STORAGE_KEY, preset);
  } catch {
    /* ignore */
  }
}

export function readStoredReducedMotion(): boolean {
  try {
    return localStorage.getItem(REDUCED_MOTION_KEY) === "1";
  } catch {
    return false;
  }
}

export function writeStoredReducedMotion(value: boolean): void {
  try {
    if (value) localStorage.setItem(REDUCED_MOTION_KEY, "1");
    else localStorage.removeItem(REDUCED_MOTION_KEY);
  } catch {
    /* ignore */
  }
}

export function applyThemeToDocument(preset: ThemePreset): void {
  document.documentElement.dataset.theme = preset;
}

export function applyReducedMotionToDocument(enabled: boolean): void {
  if (enabled) document.documentElement.dataset.reducedMotion = "1";
  else delete document.documentElement.dataset.reducedMotion;
}
