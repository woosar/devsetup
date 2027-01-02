import { getCurrentWindow } from "@tauri-apps/api/window"

/** As src-tauri/src/desktop/popup.rs names it. */
const POPUP_LABEL = "popup"

/** Whether this page is the popup of the tray icon. In a browser it never is. */
export function isPopup(): boolean {
  return (
    "__TAURI_INTERNALS__" in window && getCurrentWindow().label === POPUP_LABEL
  )
}
