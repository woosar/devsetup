import { isTauri } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"

/** Makes the system draw the title bar light or dark like the app below it. */
export function setTitleBarTheme(theme: "light" | "dark"): void {
  if (isTauri()) {
    // Only a matter of looks: without it the bar keeps the system's colour.
    getCurrentWindow().setTheme(theme).catch(console.warn)
  }
}
