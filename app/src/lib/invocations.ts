import { Channel, invoke } from "@tauri-apps/api/core"

import type {
  AppSettings,
  Autostart,
  CheckInterval,
  IfBusy,
  OptionEdit,
  Overview,
  RunScope,
  RunStart,
  TerminalAnswer,
  TerminalJob,
  TerminalTheme,
  Update,
} from "@/lib/protocol"

/**
 * One typed wrapper per Tauri command, and the only place `invoke` is called.
 * Each one matches a function in src-tauri/src/commands.rs. A refusal rejects
 * the promise with a sentence for the user.
 */

/** Tells `onUpdate` everything there is to show, now and from now on. */
export function connect(onUpdate: (update: Update) => void): Promise<void> {
  const updates = new Channel<Update>()
  updates.onmessage = onUpdate
  return invoke("connect", { updates })
}

/** Checks what every step would do, without changing anything. */
export function checkSteps(): Promise<void> {
  return invoke("check_steps")
}

/** Selects a step for the run, or leaves it out. */
export function toggleStep(step: string): Promise<void> {
  return invoke("toggle_step", { step })
}

/** Leaves every step out, or selects all if none is selected. */
export function toggleAllSteps(): Promise<void> {
  return invoke("toggle_all_steps")
}

/** Moves a step between stable releases and prereleases. */
export function switchTrack(step: string): Promise<void> {
  return invoke("switch_track", { step })
}

export function changeOption(option: string, edit: OptionEdit): Promise<void> {
  return invoke("change_option", { option, edit })
}

/** The themes devsetup can give the terminals. */
export function terminalThemes(): Promise<TerminalTheme[]> {
  return invoke<TerminalTheme[]>("terminal_themes")
}

/** Starts a run, unless sudo needs the password first. */
export function requestRun(scope: RunScope): Promise<RunStart> {
  return invoke<RunStart>("request_run", { scope })
}

/** Gives sudo the password, then starts the run that waits for it. */
export function confirmPassword(password: string): Promise<void> {
  return invoke("confirm_password", { password })
}

/** Drops the run that waits for the password. */
export function refusePassword(): Promise<void> {
  return invoke("refuse_password")
}

/** Stops the run after its current step. */
export function cancelRun(): Promise<void> {
  return invoke("cancel_run")
}

/** Leaves the results of a run. */
export function backToPlan(): Promise<void> {
  return invoke("back_to_plan")
}

/** Opens the log of the last run in the default editor. */
export function openLog(): Promise<void> {
  return invoke("open_log")
}

/** Restarts Windows in a moment and opens the app again after the sign-in. */
export function restartWindows(): Promise<void> {
  return invoke("restart_windows")
}

export function postponeRestart(): Promise<void> {
  return invoke("postpone_restart")
}

/** Starts the plan or a shell in the terminal, in place of what was there. */
export function openTerminal(
  job: TerminalJob,
  ifBusy: IfBusy
): Promise<TerminalAnswer> {
  return invoke<TerminalAnswer>("open_terminal", { job, ifBusy })
}

export function closeTerminal(ifBusy: IfBusy): Promise<TerminalAnswer> {
  return invoke<TerminalAnswer>("close_terminal", { ifBusy })
}

/** Tells `onOutput` what the terminal printed so far, and everything from now on. */
export function connectTerminal(
  onOutput: (bytes: Uint8Array) => void,
  columns: number,
  rows: number
): Promise<void> {
  const output = new Channel<ArrayBuffer>()
  output.onmessage = (bytes) => onOutput(new Uint8Array(bytes))
  return invoke("connect_terminal", { output, columns, rows })
}

export function resizeTerminal(columns: number, rows: number): Promise<void> {
  return invoke("resize_terminal", { columns, rows })
}

/** Gives the program in the terminal what the user types. */
export function typeInTerminal(text: string): Promise<void> {
  return invoke("type_in_terminal", { text })
}

/** Says that this many bytes more are on the screen, so that the program may print on. */
export function terminalDrawn(bytes: number): Promise<void> {
  return invoke("terminal_drawn", { bytes })
}

/** Ends the app, unless something still runs. Then the window is told to ask. */
export function requestQuit(): Promise<void> {
  return invoke("request_quit")
}

/** Ends the app at once, also in the middle of a run. */
export function quit(): Promise<void> {
  return invoke("quit")
}

/** The settings of the app itself. */
export function appSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("app_settings")
}

/** Sets how often the app checks for updates on its own. */
export function setCheckInterval(interval: CheckInterval): Promise<void> {
  return invoke("set_check_interval", { interval })
}

/** Sets whether the app starts hidden in the tray at the sign-in. */
export function setAutostart(autostart: Autostart): Promise<void> {
  return invoke("set_autostart", { autostart })
}

/** Tells `onOverview` what the popup of the tray icon shows, now and from now on. */
export function connectPopup(
  onOverview: (overview: Overview) => void
): Promise<void> {
  const overviews = new Channel<Overview>()
  overviews.onmessage = onOverview
  return invoke("connect_popup", { overviews })
}

/** Opens the window from the popup. */
export function openWindow(): Promise<void> {
  return invoke("open_window")
}

/** Opens the window and updates the selected tools that have an update. */
export function updateTools(): Promise<void> {
  return invoke("update_tools")
}
