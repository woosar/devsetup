import * as React from "react"

import {
  DEFAULT_PALETTE,
  PALETTE_STORAGE_KEY,
  isDarkOnly,
  isPalette,
  type Palette,
} from "@/lib/themes"
import { setTitleBarTheme } from "@/lib/title-bar"

type Theme = "dark" | "light" | "system"
type ResolvedTheme = "dark" | "light"

type ThemeProviderProps = {
  children: React.ReactNode
  defaultTheme?: Theme
  storageKey?: string
  /** Which theme (see lib/themes.ts) to wear until one is picked. */
  defaultPalette?: Palette
  paletteStorageKey?: string
  disableTransitionOnChange?: boolean
}

type ThemeProviderState = {
  theme: Theme
  setTheme: (theme: Theme) => void
  /** Light or dark as it is on screen now, with "system" worked out. */
  resolvedTheme: ResolvedTheme
  /** The theme the app wears, independent of light and dark. */
  palette: Palette
  setPalette: (palette: Palette) => void
}

const COLOR_SCHEME_QUERY = "(prefers-color-scheme: dark)"
const THEME_VALUES: Theme[] = ["dark", "light", "system"]

const ThemeProviderContext = React.createContext<
  ThemeProviderState | undefined
>(undefined)

function isTheme(value: string | null): value is Theme {
  if (value === null) {
    return false
  }

  return THEME_VALUES.includes(value as Theme)
}

function getSystemTheme(): ResolvedTheme {
  if (window.matchMedia(COLOR_SCHEME_QUERY).matches) {
    return "dark"
  }

  return "light"
}

function subscribeToSystemTheme(onChange: () => void) {
  const mediaQuery = window.matchMedia(COLOR_SCHEME_QUERY)
  mediaQuery.addEventListener("change", onChange)

  return () => {
    mediaQuery.removeEventListener("change", onChange)
  }
}

function disableTransitionsTemporarily() {
  const style = document.createElement("style")
  style.appendChild(
    document.createTextNode(
      "*,*::before,*::after{-webkit-transition:none!important;transition:none!important}"
    )
  )
  document.head.appendChild(style)

  return () => {
    window.getComputedStyle(document.body)
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        style.remove()
      })
    })
  }
}

export function ThemeProvider({
  children,
  defaultTheme = "dark",
  storageKey = "theme",
  defaultPalette = DEFAULT_PALETTE,
  paletteStorageKey = PALETTE_STORAGE_KEY,
  disableTransitionOnChange = true,
  ...props
}: ThemeProviderProps) {
  const [theme, setThemeState] = React.useState<Theme>(() => {
    const storedTheme = localStorage.getItem(storageKey)
    if (isTheme(storedTheme)) {
      return storedTheme
    }

    return defaultTheme
  })

  const [palette, setPaletteState] = React.useState<Palette>(() => {
    const storedPalette = localStorage.getItem(paletteStorageKey)
    if (isPalette(storedPalette)) {
      return storedPalette
    }

    return defaultPalette
  })

  // Light or dark as the system has it, kept current while the app runs.
  const systemTheme = React.useSyncExternalStore(
    subscribeToSystemTheme,
    getSystemTheme
  )
  // A dark-only theme wears dark whatever mode is picked.
  const resolvedTheme: ResolvedTheme = isDarkOnly(palette)
    ? "dark"
    : theme === "system"
      ? systemTheme
      : theme

  const setPalette = React.useCallback(
    (nextPalette: Palette) => {
      localStorage.setItem(paletteStorageKey, nextPalette)
      setPaletteState(nextPalette)
    },
    [paletteStorageKey]
  )

  const setTheme = React.useCallback(
    (nextTheme: Theme) => {
      localStorage.setItem(storageKey, nextTheme)
      setThemeState(nextTheme)
    },
    [storageKey]
  )

  React.useEffect(() => {
    const root = document.documentElement
    const restoreTransitions = disableTransitionOnChange
      ? disableTransitionsTemporarily()
      : null

    root.classList.remove("light", "dark")
    root.classList.add(resolvedTheme)

    if (restoreTransitions) {
      restoreTransitions()
    }
  }, [resolvedTheme, disableTransitionOnChange])

  // The title bar belongs to the system, which has to be told.
  React.useEffect(() => {
    setTitleBarTheme(resolvedTheme)
  }, [resolvedTheme])

  React.useEffect(() => {
    const root = document.documentElement
    const restoreTransitions = disableTransitionOnChange
      ? disableTransitionsTemporarily()
      : null

    root.dataset.theme = palette

    if (restoreTransitions) {
      restoreTransitions()
    }
  }, [palette, disableTransitionOnChange])

  React.useEffect(() => {
    const handleStorageChange = (event: StorageEvent) => {
      if (event.storageArea !== localStorage) {
        return
      }

      // Another tab picked a theme: wear it here too.
      if (event.key === paletteStorageKey) {
        setPaletteState(
          isPalette(event.newValue) ? event.newValue : defaultPalette
        )
        return
      }

      if (event.key !== storageKey) {
        return
      }

      if (isTheme(event.newValue)) {
        setThemeState(event.newValue)
        return
      }

      setThemeState(defaultTheme)
    }

    window.addEventListener("storage", handleStorageChange)

    return () => {
      window.removeEventListener("storage", handleStorageChange)
    }
  }, [defaultTheme, storageKey, defaultPalette, paletteStorageKey])

  const value = React.useMemo(
    () => ({
      theme,
      setTheme,
      resolvedTheme,
      palette,
      setPalette,
    }),
    [theme, setTheme, resolvedTheme, palette, setPalette]
  )

  return (
    <ThemeProviderContext.Provider {...props} value={value}>
      {children}
    </ThemeProviderContext.Provider>
  )
}

export const useTheme = () => {
  const context = React.useContext(ThemeProviderContext)

  if (context === undefined) {
    throw new Error("useTheme must be used within a ThemeProvider")
  }

  return context
}
