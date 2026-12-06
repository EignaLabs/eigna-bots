import React, { createContext, useContext } from "react";
import { Platform } from "react-native";
import {
  DEFAULT_UI_FONT,
  EignaThemePalette,
  FontWeightSet,
  fontSetForFamily,
  paletteForMode,
  ThemeMode,
  UiFontFamily,
} from "./tokens";

interface ThemeContextValue {
  mode: ThemeMode;
  theme: EignaThemePalette;
  uiFont: UiFontFamily;
  fonts: FontWeightSet;
  setMode: (mode: ThemeMode) => void;
  toggleMode: () => void;
  setUiFont: (font: UiFontFamily) => void;
}

const ThemeContext = createContext<ThemeContextValue>({
  mode: "light",
  theme: paletteForMode("light"),
  uiFont: DEFAULT_UI_FONT,
  fonts: fontSetForFamily(DEFAULT_UI_FONT, Platform.OS),
  setMode: () => {},
  toggleMode: () => {},
  setUiFont: () => {},
});

export const ThemeProvider: React.FC<{
  mode: ThemeMode;
  setMode: (mode: ThemeMode) => void;
  uiFont?: UiFontFamily;
  setUiFont?: (font: UiFontFamily) => void;
  children: React.ReactNode;
}> = ({
  mode,
  setMode,
  uiFont = DEFAULT_UI_FONT,
  setUiFont = () => {},
  children,
}) => {
  const value: ThemeContextValue = {
    mode,
    theme: paletteForMode(mode),
    uiFont,
    fonts: fontSetForFamily(uiFont, Platform.OS),
    setMode,
    toggleMode: () => setMode(mode === "light" ? "dark" : "light"),
    setUiFont,
  };
  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

export function useTheme(): ThemeContextValue {
  return useContext(ThemeContext);
}
