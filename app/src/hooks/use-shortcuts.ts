import * as React from "react"

/** What each key does now. A key that isn't in here does what the browser does. */
export type Shortcuts = Readonly<Record<string, () => void>>

const TYPING = "input, textarea, select, [contenteditable='true']"
const DIALOG = "[role='dialog'], [role='alertdialog']"
const CONTROL = "button, a, [role='switch'], [role='radio'], [role='checkbox']"

/** Keys that a focused control needs for itself. */
const CONTROL_KEYS = new Set([
  "Enter",
  " ",
  "Tab",
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
])

/** Whether `event` is meant for the app and not for a field, a dialog or a control. */
export function isShortcut(event: KeyboardEvent): boolean {
  if (
    event.defaultPrevented ||
    event.ctrlKey ||
    event.metaKey ||
    event.altKey ||
    document.querySelector(DIALOG) !== null
  ) {
    return false
  }
  const target = event.target
  if (!(target instanceof Element)) {
    return true
  }
  return (
    target.closest(TYPING) === null &&
    !(target.closest(CONTROL) !== null && CONTROL_KEYS.has(event.key)) &&
    !(event.key === "Tab" && event.shiftKey)
  )
}

/** Runs the shortcuts while the app is open. Letters work in either case. */
export function useShortcuts(shortcuts: Shortcuts): void {
  const handleKey = React.useEffectEvent((event: KeyboardEvent) => {
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key
    const action = shortcuts[key]
    if (action !== undefined && isShortcut(event)) {
      event.preventDefault()
      action()
    }
  })

  React.useEffect(() => {
    const listener = (event: KeyboardEvent) => handleKey(event)
    window.addEventListener("keydown", listener)
    return () => window.removeEventListener("keydown", listener)
  }, [])
}
