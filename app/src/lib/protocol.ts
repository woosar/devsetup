/**
 * What Rust tells the window, and what the window asks for. Each type mirrors
 * one in src-tauri/src/dto/; the Rust side owns the meaning.
 */

/** What a value means to the reader. Colours follow from it, never from texts. */
export type Tone =
  "plain" | "ok" | "changed" | "update" | "install" | "fail" | "dim" | "running"

export type StepGroup = "base" | "shell" | "languages" | "containers"

/** A line a step printed, with the marker the console shows in front of it. */
export interface Line {
  marker: string
  markerTone: Tone
  text: string
  tone: Tone
}

/** The outcome of one tool. */
export interface ToolRecord {
  tool: string
  action: string
  tone: Tone
  installed: string
  latest: string
  note: string
}

/** A step as the plan shows it. */
export interface Step {
  id: string
  label: string
  group: StepGroup
  choice: "selected" | "deselected" | "off"
  /** null if the step only has stable releases. */
  track: "stable" | "prerelease" | null
  installed: string
  latest: string
  action: string
  tone: Tone
  records: ToolRecord[]
}

/** A step of a run, while it goes on and in its results. */
export interface RunStep {
  id: string
  state: "queued" | "running" | "done" | "failed" | "missed"
  installed: string
  latest: string
  action: string
  tone: Tone
  records: ToolRecord[]
  failures: string[]
}

export type OptionValue =
  | { kind: "flag"; on: boolean }
  | { kind: "text"; default: string; now: string }
  | { kind: "choice"; choices: string[]; now: string }

export interface RunOption {
  /** How the command line spells it, which also names it here. */
  id: string
  label: string
  /** The step it belongs to; null for an option of the whole run. */
  step: string | null
  value: OptionValue
}

export type OptionEdit =
  | { kind: "flip" }
  | { kind: "text"; text: string }
  | { kind: "choose"; choice: string }

export type Check =
  | { state: "notChecked" }
  | { state: "checking"; current: string | null; done: number; total: number }
  | { state: "done" }
  | { state: "failed"; error: string }

export interface PlanCounts {
  selected: number
  update: number
  install: number
  current: number
  failed: number
}

export interface Run {
  dryRun: boolean
  steps: RunStep[]
  done: number
  current: string | null
  elapsedMs: number
  cancelling: boolean
}

export interface Results {
  dryRun: boolean
  steps: RunStep[]
  counts: { changed: number; failed: number; current: number; skipped: number }
  elapsedMs: number
  exitCode: number
  /** Why devsetup could not run at all. */
  error: string | null
  cancelled: boolean
  canRetry: boolean
  followUps: string[]
  log: string | null
  restart: "open" | "scheduled" | "settled"
  /** How long Windows waits before a restart. */
  restartDelaySeconds: string
}

export type Phase =
  | { name: "planning" }
  | { name: "running"; run: Run }
  | { name: "finished"; results: Results }

export interface Workspace {
  unsupported: string | null
  resumed: boolean
  platform: string | null
  check: Check
  /** What happened since the last check; null if it is up to date. */
  staleBecause: "optionsChanged" | "ranInTerminal" | null
  /** The app starts no check or run of its own meanwhile. */
  runsInTerminal: boolean
  steps: Step[]
  counts: PlanCounts
  options: RunOption[]
  dryRun: boolean
  /** The same run on the command line. */
  command: string
  phase: Phase
}

export type Source = "check" | "run"
export type Interrupted = "run" | "terminal"

export type TerminalJob = "run" | "shell"

/** The terminal at the bottom of the window. */
export interface TerminalInfo {
  /** Another one for each terminal. */
  id: number
  job: TerminalJob
  title: string
  state: { name: "running" } | { name: "ended"; code: number }
}

/** What to do if something still runs in the terminal. */
export type IfBusy = "ask" | "end"
export type TerminalAnswer = "done" | "busy"

export type Update =
  | { kind: "workspace"; workspace: Workspace }
  | { kind: "lines"; source: Source; step: string; lines: Line[] }
  | { kind: "linesCleared"; source: Source }
  | { kind: "terminal"; terminal: TerminalInfo | null }
  /** Quitting now would end a run or what runs in the terminal. */
  | { kind: "closeRequested"; interrupts: Interrupted }
  /** An update asked for in the tray waits for the password. */
  | { kind: "passwordNeeded" }
  /** What was asked for in the tray can't be done. */
  | { kind: "refused"; reason: string }

export type RunScope = "selected" | "failed"
export type RunStart = "started" | "passwordNeeded"

/** How often the app checks for updates on its own. */
export type CheckInterval = "6h" | "12h" | "daily" | "weekly" | "off"

export type Autostart = "on" | "off"

/** The settings of the app itself, as opposed to the options of a run. */
export interface AppSettings {
  checkInterval: CheckInterval
  autostart: Autostart
}

/** A tool as the popup of the tray icon lists it. */
export interface ToolStatus {
  step: string
  tool: string
  installed: string
  latest: string
  standing: "current" | "outdated" | "missing" | "unclear"
}

/** What the popup of the tray icon shows. */
export interface Overview {
  /** Seconds since 1970; null before the first check. */
  checkedAt: number | null
  activity: "idle" | "checking" | "running"
  /** How many tools Update would update. */
  updates: number
  /** Those with an update come first. */
  tools: ToolStatus[]
}

/** A theme devsetup can give the terminals. */
export interface TerminalTheme {
  slug: string
  name: string
  background: string
  foreground: string
  cursor: string
  /** The 16 ANSI colours in order. */
  ansi: string[]
}
