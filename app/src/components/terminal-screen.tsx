import * as React from "react"
import { FitAddon } from "@xterm/addon-fit"
import { Terminal, type ITheme } from "@xterm/xterm"
import "@xterm/xterm/css/xterm.css"

import {
  connectTerminal,
  resizeTerminal,
  terminalDrawn,
  typeInTerminal,
} from "@/lib/invocations"
import { reportErrors } from "@/lib/report-errors"
import { inOrder } from "@/lib/in-order"

const FONT_SIZE = 13
const FONT = '"Geist Mono Variable", monospace'
/** Rust lets a program get 512 KiB ahead, so this is often enough to tell it. */
const DRAWN_STEP = 64 * 1024

/** The screen and keyboard of the program that runs in the terminal. */
export function TerminalScreen({ isRunning }: { isRunning: boolean }) {
  const frame = React.useRef<HTMLDivElement>(null)
  const screen = React.useRef<Terminal>(null)

  React.useEffect(() => {
    const element = frame.current
    if (element === null) {
      return
    }
    const terminal = new Terminal({
      fontFamily: FONT,
      fontSize: FONT_SIZE,
      cursorBlink: true,
      scrollback: 10_000,
      theme: themeOf(element),
      // Programs pick colours for a dark background, and the app can be light.
      minimumContrastRatio: 4.5,
    })
    const fit = new FitAddon()
    terminal.loadAddon(fit)
    screen.current = terminal
    let isOpen = true
    let stopWatching = () => {}

    const start = () => {
      if (!isOpen) {
        return
      }
      terminal.open(element)
      fit.fit()
      terminal.onData(inOrder(typeInTerminal))
      terminal.attachCustomKeyEventHandler((event) => !copies(event, terminal))
      reportErrors(
        connectTerminal(
          (bytes) => isOpen && terminal.write(bytes, () => drawn(bytes.length)),
          terminal.cols,
          terminal.rows
        )
      )
      terminal.onResize(({ cols, rows }) =>
        reportErrors(resizeTerminal(cols, rows))
      )
      stopWatching = watch(element, {
        onSize: () => fit.fit(),
        onTheme: () => {
          terminal.options.theme = themeOf(element)
        },
      })
      terminal.focus()
    }

    let untold = 0
    const drawn = (bytes: number) => {
      untold += bytes
      if (untold >= DRAWN_STEP) {
        reportErrors(terminalDrawn(untold))
        untold = 0
      }
    }

    // It measures the characters once, so the font has to be there.
    void document.fonts.load(`${FONT_SIZE}px ${FONT}`).then(start, start)
    return () => {
      isOpen = false
      screen.current = null
      stopWatching()
      terminal.dispose()
    }
  }, [])

  // The keys of the app work again once the program ended.
  React.useEffect(() => {
    if (!isRunning && screen.current !== null) {
      screen.current.options.disableStdin = true
      screen.current.options.cursorBlink = false
      screen.current.blur()
    }
  }, [isRunning])

  return (
    <div className="min-h-0 flex-1 py-2 pr-1 pl-6">
      <div
        ref={frame}
        className="h-full overflow-hidden bg-background text-foreground"
      />
    </div>
  )
}

/** Copies the selection with Ctrl+Shift+C, because Ctrl+C belongs to the program. */
function copies(event: KeyboardEvent, terminal: Terminal): boolean {
  const isCopy =
    event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c"
  if (isCopy && event.type === "keydown") {
    event.preventDefault()
    if (terminal.hasSelection()) {
      reportErrors(navigator.clipboard.writeText(terminal.getSelection()))
    }
  }
  return isCopy
}

/** The colours of the app, as the browser worked them out. */
function themeOf(element: Element): ITheme {
  const { backgroundColor, color } = getComputedStyle(element)
  return {
    background: backgroundColor,
    foreground: color,
    cursor: color,
    cursorAccent: backgroundColor,
  }
}

/** Says when the terminal has another size or the app another theme. */
function watch(
  element: Element,
  { onSize, onTheme }: { onSize: () => void; onTheme: () => void }
): () => void {
  const sizes = new ResizeObserver(onSize)
  sizes.observe(element)
  const themes = new MutationObserver(onTheme)
  themes.observe(document.documentElement, {
    attributeFilter: ["class", "data-theme"],
  })
  return () => {
    sizes.disconnect()
    themes.disconnect()
  }
}
