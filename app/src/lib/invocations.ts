import { Channel, invoke } from "@tauri-apps/api/core"

import type {
  OptionEdit,
  RunScope,
  RunStart,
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

/** Ends the app at once, also in the middle of a run. */
export function quit(): Promise<void> {
  return invoke("quit")
}
