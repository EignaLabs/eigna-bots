import React, { createContext, useContext } from "react";
import { Platform } from "react-native";
import {
  BrandThemePalette,
  DEFAULT_UI_FONT,
  EignaThemePalette,
  FontWeightSet,
  fontSetForFamily,
  paletteForMode,
  paletteForModeAndBrand,
  ThemeMode,
  UiFontFamily,
} from "./tokens";

interface ThemeContextValue {
  mode: ThemeMode;
  theme: EignaThemePalette;
  brandTheme: BrandThemePalette | null;
  applyBrandTheme: boolean;
  uiFont: UiFontFamily;
  fonts: FontWeightSet;
  setMode: (mode: ThemeMode) => void;
  toggleMode: () => void;
  setUiFont: (font: UiFontFamily) => void;
}

const ThemeContext = createContext<ThemeContextValue>({
  mode: "light",
  theme: paletteForMode("light"),
  brandTheme: null,
  applyBrandTheme: true,
  uiFont: DEFAULT_UI_FONT,
  fonts: fontSetForFamily(DEFAULT_UI_FONT, Platform.OS),
  setMode: () => {},
  toggleMode: () => {},
  setUiFont: () => {},
});

export const ThemeProvider: React.FC<{
  mode: ThemeMode;
  setMode: (mode: ThemeMode) => void;
  brandTheme?: BrandThemePalette | null;
  applyBrandTheme?: boolean;
  uiFont?: UiFontFamily;
  setUiFont?: (font: UiFontFamily) => void;
  children: React.ReactNode;
}> = ({
  mode,
  setMode,
  brandTheme = null,
  applyBrandTheme = true,
  uiFont = DEFAULT_UI_FONT,
  setUiFont = () => {},
  children,
}) => {
  const effectiveBrand = applyBrandTheme ? brandTheme : null;
  const value: ThemeContextValue = {
    mode,
    theme: paletteForModeAndBrand(mode, effectiveBrand),
    brandTheme,
    applyBrandTheme,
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
