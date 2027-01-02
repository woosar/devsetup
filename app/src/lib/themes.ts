/**
 * The themes the app can wear. Each one is a CSS file under
 * styles/themes/ that fills the shared tokens for light and dark, picked by
 * <html data-theme="…">. This registry is what the picker lists; adding a
 * theme means a new CSS file, its import in index.css and a new entry here.
 *
 * The inline script in index.html repeats the storage keys, the
 * list, the dark-only ones and the default, so the right theme is set before the first paint.
 */
export const PALETTES = [
  "github",
  "jade",
  "tokyonight",
  "catppuccin",
  "gruvbox-material",
  "nordfox",
  "rose-pine",
] as const

export type Palette = (typeof PALETTES)[number]

export const PALETTE_NAMES: Record<Palette, string> = {
  github: "GitHub",
  jade: "Jade",
  tokyonight: "Tokyo Night",
  catppuccin: "Catppuccin",
  "gruvbox-material": "Gruvbox",
  nordfox: "Nordfox",
  "rose-pine": "Rosé Pine",
}

export const DEFAULT_PALETTE: Palette = "github"

export const PALETTE_STORAGE_KEY = "palette"

export const isPalette = (value: string | null): value is Palette =>
  value !== null && (PALETTES as readonly string[]).includes(value)

/** Themes without a light variant: they stay dark whatever mode is picked. */
const DARK_ONLY: readonly Palette[] = ["nordfox"]

export const isDarkOnly = (palette: Palette): boolean =>
  DARK_ONLY.includes(palette)

/**
 * A theme drawn in miniature for the picker. Its own colors, not the page's:
 * the page only ever has the current theme's variables.
 */
export interface PalettePreview {
  page: string
  glow: string
  card: string
  border: string
  nav: string
  accent: string
  accentFill: string
  muted: string
  danger: string
  dangerFill: string
  /** The colors that make the theme, as dots under the miniature. */
  swatches: readonly string[]
  /** Corner radius of the miniature's parts: round for Violet, cut for Jade. */
  radius: string
}

export const PALETTE_PREVIEWS: Record<
  Palette,
  Record<"light" | "dark", PalettePreview>
> = {
  github: {
    dark: {
      page: "#0d1117",
      glow: "#58a6ff33",
      card: "#161b22",
      border: "#30363d",
      nav: "#010409",
      accent: "#58a6ff",
      accentFill: "#58a6ff33",
      muted: "#8b949e",
      danger: "#f85149",
      dangerFill: "#f8514924",
      swatches: ["#0d1117", "#e6edf3", "#58a6ff", "#bc8cff", "#f85149"],
      radius: "4px",
    },
    light: {
      page: "#ffffff",
      glow: "#0969da33",
      card: "#f6f8fa",
      border: "#d0d7de",
      nav: "#f6f8fa",
      accent: "#0969da",
      accentFill: "#0969da33",
      muted: "#656d76",
      danger: "#d1242f",
      dangerFill: "#d1242f24",
      swatches: ["#ffffff", "#1f2328", "#0969da", "#8250df", "#d1242f"],
      radius: "4px",
    },
  },
  jade: {
    dark: {
      page: "#111c18",
      glow: "rgb(80 148 117 / 30%)",
      card: "rgb(35 55 43 / 30%)",
      border: "#23372b",
      nav: "rgb(21 34 29 / 75%)",
      accent: "#509475",
      accentFill: "rgb(80 148 117 / 32%)",
      muted: "#8e9677",
      danger: "#db9f9c",
      dangerFill: "rgb(219 159 156 / 14%)",
      swatches: ["#111c18", "#c1c497", "#509475", "#2dd5b7", "#db9f9c"],
      radius: "3px",
    },
    light: {
      page: "#f3f2de",
      glow: "rgb(80 148 117 / 20%)",
      card: "rgb(255 255 248 / 65%)",
      border: "rgb(35 55 43 / 16%)",
      nav: "rgb(255 255 248 / 70%)",
      accent: "#3e7a5e",
      accentFill: "rgb(80 148 117 / 24%)",
      muted: "#5a6b5f",
      danger: "#b5524c",
      dangerFill: "rgb(219 159 156 / 30%)",
      swatches: ["#f3f2de", "#1b2a23", "#3e7a5e", "#2dd5b7", "#b5524c"],
      radius: "3px",
    },
  },
  tokyonight: {
    dark: {
      page: "#1a1b26",
      glow: "#7aa2f733",
      card: "#292e42",
      border: "#3b4261",
      nav: "#16161e",
      accent: "#7aa2f7",
      accentFill: "#7aa2f733",
      muted: "#a9b1d6",
      danger: "#f7768e",
      dangerFill: "#f7768e24",
      swatches: ["#1a1b26", "#c0caf5", "#7aa2f7", "#bb9af7", "#f7768e"],
      radius: "4px",
    },
    light: {
      page: "#e1e2e7",
      glow: "#2e7de933",
      card: "#d0d5e3",
      border: "#a8aecb",
      nav: "#d0d5e3",
      accent: "#2e7de9",
      accentFill: "#2e7de933",
      muted: "#6172b0",
      danger: "#f52a65",
      dangerFill: "#f52a6524",
      swatches: ["#e1e2e7", "#3760bf", "#2e7de9", "#9854f1", "#f52a65"],
      radius: "4px",
    },
  },
  catppuccin: {
    dark: {
      page: "#1e1e2e",
      glow: "#cba6f733",
      card: "#313244",
      border: "#45475a",
      nav: "#181825",
      accent: "#cba6f7",
      accentFill: "#cba6f733",
      muted: "#a6adc8",
      danger: "#f38ba8",
      dangerFill: "#f38ba824",
      swatches: ["#1e1e2e", "#cdd6f4", "#cba6f7", "#f5c2e7", "#f38ba8"],
      radius: "4px",
    },
    light: {
      page: "#eff1f5",
      glow: "#8839ef33",
      card: "#e6e9ef",
      border: "#bcc0cc",
      nav: "#e6e9ef",
      accent: "#8839ef",
      accentFill: "#8839ef33",
      muted: "#6c6f85",
      danger: "#d20f39",
      dangerFill: "#d20f3924",
      swatches: ["#eff1f5", "#4c4f69", "#8839ef", "#ea76cb", "#d20f39"],
      radius: "4px",
    },
  },
  "gruvbox-material": {
    dark: {
      page: "#282828",
      glow: "#7daea333",
      card: "#32302f",
      border: "#5a524c",
      nav: "#1b1b1b",
      accent: "#7daea3",
      accentFill: "#7daea333",
      muted: "#a89984",
      danger: "#ea6962",
      dangerFill: "#ea696224",
      swatches: ["#282828", "#d4be98", "#7daea3", "#d3869b", "#ea6962"],
      radius: "4px",
    },
    light: {
      page: "#fbf1c7",
      glow: "#45707a33",
      card: "#f4e8be",
      border: "#ddccab",
      nav: "#f2e5bc",
      accent: "#45707a",
      accentFill: "#45707a33",
      muted: "#7c6f64",
      danger: "#c14a4a",
      dangerFill: "#c14a4a24",
      swatches: ["#fbf1c7", "#654735", "#45707a", "#945e80", "#c14a4a"],
      radius: "4px",
    },
  },
  nordfox: {
    dark: {
      page: "#2e3440",
      glow: "#81a1c133",
      card: "#39404f",
      border: "#5a657d",
      nav: "#232831",
      accent: "#81a1c1",
      accentFill: "#81a1c133",
      muted: "#abb1bb",
      danger: "#bf616a",
      dangerFill: "#bf616a24",
      swatches: ["#2e3440", "#cdcecf", "#81a1c1", "#b48ead", "#bf616a"],
      radius: "4px",
    },
    light: {
      page: "#2e3440",
      glow: "#81a1c133",
      card: "#39404f",
      border: "#5a657d",
      nav: "#232831",
      accent: "#81a1c1",
      accentFill: "#81a1c133",
      muted: "#abb1bb",
      danger: "#bf616a",
      dangerFill: "#bf616a24",
      swatches: ["#2e3440", "#cdcecf", "#81a1c1", "#b48ead", "#bf616a"],
      radius: "4px",
    },
  },
  "rose-pine": {
    dark: {
      page: "#191724",
      glow: "#c4a7e733",
      card: "#1f1d2e",
      border: "#403d52",
      nav: "#16141f",
      accent: "#c4a7e7",
      accentFill: "#c4a7e733",
      muted: "#908caa",
      danger: "#eb6f92",
      dangerFill: "#eb6f9224",
      swatches: ["#191724", "#e0def4", "#c4a7e7", "#ebbcba", "#eb6f92"],
      radius: "4px",
    },
    light: {
      page: "#faf4ed",
      glow: "#907aa933",
      card: "#fffaf3",
      border: "#dfdad9",
      nav: "#f2e9e1",
      accent: "#907aa9",
      accentFill: "#907aa933",
      muted: "#797593",
      danger: "#b4637a",
      dangerFill: "#b4637a24",
      swatches: ["#faf4ed", "#464261", "#907aa9", "#d7827e", "#b4637a"],
      radius: "4px",
    },
  },
}
