import { createContext, useCallback, useContext, useLayoutEffect, useMemo, useState, type ReactNode } from "react";

import {
  applyReducedMotionToDocument,
  applyThemeToDocument,
  readStoredReducedMotion,
  readStoredTheme,
  writeStoredReducedMotion,
  writeStoredTheme,
  type ThemePreset,
} from "./themeStorage";

type ThemeContextValue = {
  preset: ThemePreset;
  setPreset: (p: ThemePreset) => void;
  reducedMotion: boolean;
  setReducedMotion: (v: boolean) => void;
};

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [preset, setPresetState] = useState<ThemePreset>(() => readStoredTheme());
  const [reducedMotion, setReducedMotionState] = useState(() => readStoredReducedMotion());

  useLayoutEffect(() => {
    applyThemeToDocument(preset);
  }, [preset]);

  useLayoutEffect(() => {
    applyReducedMotionToDocument(reducedMotion);
  }, [reducedMotion]);

  const setPreset = useCallback((p: ThemePreset) => {
    setPresetState(p);
    writeStoredTheme(p);
    applyThemeToDocument(p);
  }, []);

  const setReducedMotion = useCallback((v: boolean) => {
    setReducedMotionState(v);
    writeStoredReducedMotion(v);
    applyReducedMotionToDocument(v);
  }, []);

  const value = useMemo(
    () => ({ preset, setPreset, reducedMotion, setReducedMotion }),
    [preset, reducedMotion, setPreset, setReducedMotion],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used within ThemeProvider");
  return ctx;
}
