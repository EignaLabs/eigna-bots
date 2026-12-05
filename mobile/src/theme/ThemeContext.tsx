import React, { createContext, useContext } from "react";
import { EignaThemePalette, ThemeMode, paletteForMode } from "./tokens";

interface ThemeContextValue {
  mode: ThemeMode;
  theme: EignaThemePalette;
  setMode: (mode: ThemeMode) => void;
  toggleMode: () => void;
}

const ThemeContext = createContext<ThemeContextValue>({
  mode: "light",
  theme: paletteForMode("light"),
  setMode: () => {},
  toggleMode: () => {},
});

export const ThemeProvider: React.FC<{
  mode: ThemeMode;
  setMode: (mode: ThemeMode) => void;
  children: React.ReactNode;
}> = ({ mode, setMode, children }) => {
  const value: ThemeContextValue = {
    mode,
    theme: paletteForMode(mode),
    setMode,
    toggleMode: () => setMode(mode === "light" ? "dark" : "light"),
  };
  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

export function useTheme(): ThemeContextValue {
  return useContext(ThemeContext);
}
