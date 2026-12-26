/*
 * Personal appearance preferences: theme, accent, density, motion, text scale.
 * Stored in the webview's localStorage only; nothing leaves the device.
 */

export type ThemeId = "paper" | "bone" | "graphite" | "night";
export type AccentId = "teal" | "moss" | "amber" | "rust" | "azure" | "iris";
export type DensityId = "cozy" | "compact";
export type MotionId = "full" | "brisk" | "still";

export type Appearance = {
  theme: ThemeId;
  accent: AccentId;
  density: DensityId;
  motion: MotionId;
  textScale: number;
};

export const themes: { id: ThemeId; name: string; hint: string }[] = [
  { id: "paper", name: "Paper", hint: "Bright ink-on-paper" },
  { id: "bone", name: "Bone", hint: "Warm daylight" },
  { id: "graphite", name: "Graphite", hint: "Neutral instrument dark" },
  { id: "night", name: "Night", hint: "Deep blue dark" },
];

export const accents: { id: AccentId; name: string }[] = [
  { id: "teal", name: "Teal" },
  { id: "moss", name: "Moss" },
  { id: "amber", name: "Amber" },
  { id: "rust", name: "Rust" },
  { id: "azure", name: "Azure" },
  { id: "iris", name: "Iris" },
];

const THEME_IDS: ThemeId[] = ["paper", "bone", "graphite", "night"];
const ACCENT_IDS: AccentId[] = ["teal", "moss", "amber", "rust", "azure", "iris"];
const DENSITY_IDS: DensityId[] = ["cozy", "compact"];
const MOTION_IDS: MotionId[] = ["full", "brisk", "still"];
const TEXT_SCALE_MIN = 90;
const TEXT_SCALE_MAX = 200;

const STORAGE_KEY = "attentracker.appearance.v1";

const defaults: Appearance = {
  theme: "paper",
  accent: "teal",
  density: "cozy",
  motion: "full",
  textScale: 100,
};

// Stored values are validated against whitelists so a corrupt or foreign
// entry can never inject unexpected attribute values into the document.
function readStored(): Appearance {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...defaults };
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const stored: Appearance = { ...defaults };
    if (THEME_IDS.includes(parsed.theme as ThemeId)) stored.theme = parsed.theme as ThemeId;
    if (ACCENT_IDS.includes(parsed.accent as AccentId)) stored.accent = parsed.accent as AccentId;
    if (DENSITY_IDS.includes(parsed.density as DensityId)) stored.density = parsed.density as DensityId;
    if (MOTION_IDS.includes(parsed.motion as MotionId)) stored.motion = parsed.motion as MotionId;
    if (typeof parsed.textScale === "number" && Number.isFinite(parsed.textScale)) {
      stored.textScale = Math.min(TEXT_SCALE_MAX, Math.max(TEXT_SCALE_MIN, Math.round(parsed.textScale)));
    }
    return stored;
  } catch {
    return { ...defaults };
  }
}

// Applied before the app mounts so a saved theme never flashes the default.
export function applyAppearance(a: Appearance): void {
  const root = document.documentElement;
  root.dataset.theme = a.theme;
  root.dataset.accent = a.accent;
  root.dataset.density = a.density;
  root.dataset.motion = a.motion;
  root.style.setProperty("--text-scale", String(a.textScale / 100));
}

export function persistAppearance(a: Appearance): boolean {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(a));
    return true;
  } catch (error) {
    console.warn("Appearance preferences stay in memory only", error);
    return false;
  }
}

export function resetAppearance(): void {
  Object.assign(appearance, defaults);
}

export const appearance = $state(readStored());

export function clampTextScale(value: number): number {
  return Math.min(TEXT_SCALE_MAX, Math.max(TEXT_SCALE_MIN, Math.round(value)));
}
