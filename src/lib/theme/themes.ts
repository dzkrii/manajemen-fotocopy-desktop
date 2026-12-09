export type ThemeKind = "light" | "dark";

export type ThemeId = "terang" | "krem" | "gelap" | "malam";

export type ThemePreference = ThemeId | "sistem";

export interface ThemePreviewPalette {
  bgApp: string;
  bgSurface: string;
  bgSubtle: string;
  border: string;
  textPrimary: string;
  textMuted: string;
  accent: string;
  success: string;
}

export interface ThemeDefinition {
  id: ThemeId;
  name: string;
  kind: ThemeKind;
  description: string;
  preview: ThemePreviewPalette;
}

export const THEME_STORAGE_KEY = "manajemen-fotocopy.theme";
export const DEFAULT_LIGHT_THEME: ThemeId = "terang";
export const DEFAULT_DARK_THEME: ThemeId = "gelap";
export const DEFAULT_THEME_PREFERENCE: ThemePreference = "sistem";

export const THEMES: readonly ThemeDefinition[] = [
  {
    id: "terang",
    name: "Terang",
    kind: "light",
    description: "Tampilan bersih dengan aksen biru klasik.",
    preview: {
      bgApp: "#f4f5f7",
      bgSurface: "#ffffff",
      bgSubtle: "#f8f9fb",
      border: "#cbd2dd",
      textPrimary: "#111827",
      textMuted: "#5c6472",
      accent: "#1d4ed8",
      success: "#047857",
    },
  },
  {
    id: "krem",
    name: "Krem Hangat",
    kind: "light",
    description: "Nuansa kertas hangat yang lembut di mata.",
    preview: {
      bgApp: "#f3ede2",
      bgSurface: "#fffcf5",
      bgSubtle: "#f8f3ea",
      border: "#c9bca6",
      textPrimary: "#1f1a14",
      textMuted: "#635748",
      accent: "#0f766e",
      success: "#15803d",
    },
  },
  {
    id: "gelap",
    name: "Gelap",
    kind: "dark",
    description: "Mode gelap netral dengan kontras seimbang.",
    preview: {
      bgApp: "#0f1218",
      bgSurface: "#171b24",
      bgSubtle: "#1d222d",
      border: "#3c465b",
      textPrimary: "#f3f4f6",
      textMuted: "#94a3b8",
      accent: "#3b82f6",
      success: "#34d399",
    },
  },
  {
    id: "malam",
    name: "Biru Malam",
    kind: "dark",
    description: "Biru malam teduh untuk kenyamanan kerja malam.",
    preview: {
      bgApp: "#09111e",
      bgSurface: "#0f1a2e",
      bgSubtle: "#16233b",
      border: "#344e78",
      textPrimary: "#eef4ff",
      textMuted: "#8fa7cc",
      accent: "#38bdf8",
      success: "#34d399",
    },
  },
] as const;

const THEME_MAP = new Map<ThemeId, ThemeDefinition>(
  THEMES.map((theme) => [theme.id, theme]),
);

export function isThemeId(value: unknown): value is ThemeId {
  return typeof value === "string" && THEME_MAP.has(value as ThemeId);
}

export function isThemePreference(value: unknown): value is ThemePreference {
  return value === "sistem" || isThemeId(value);
}

export function getThemeDefinition(id: ThemeId): ThemeDefinition {
  return THEME_MAP.get(id) ?? THEMES[0];
}

export function getThemesByKind(kind: ThemeKind): ThemeDefinition[] {
  return THEMES.filter((theme) => theme.kind === kind);
}

export function resolveThemePreference(
  preference: ThemePreference,
  systemPrefersDark: boolean,
): ThemeId {
  if (preference === "sistem") {
    return systemPrefersDark ? DEFAULT_DARK_THEME : DEFAULT_LIGHT_THEME;
  }
  return isThemeId(preference) ? preference : DEFAULT_LIGHT_THEME;
}
