import { mockIPC, mockWindows } from "@tauri-apps/api/mocks"

import {
  OVERVIEW,
  outputOf,
  PLAN,
  resultsOf,
  runStep,
  SCENES,
  STEPS,
} from "@/dev/scenes"
import type { Overview, RunStep, Update, Workspace } from "@/lib/protocol"

const LINE_MS = 60

/**
 * Answers the commands without Rust. It starts as the scene called `name`, and
 * a run plays through without doing anything. `password` asks for one first
 * (anything but "wrong" is right); `close` asks to quit during a run; `popup`
 * shows the popup of the tray icon.
 */
export function play(name: string): void {
  let workspace: Workspace = SCENES[name] ?? PLAN
  let send: (update: Update) => void = () => undefined
  let isCancelled = false
  let terminalId = 0
  let print: (text: string) => void = () => undefined

  const show = (changes: Partial<Workspace>) => {
    workspace = { ...workspace, ...changes }
    send({ kind: "workspace", workspace })
  }

  // Development connects twice, but there is only one run.
  let isRunning = false

  const run = async () => {
    if (isRunning) {
      return
    }
    isRunning = true
    const started = performance.now()
    const states: RunStep[] = STEPS.map((step) => runStep(step, "queued"))
    const showRun = (done: number, current: string) =>
      show({
        phase: {
          name: "running",
          run: {
            dryRun: false,
            steps: [...states],
            done,
            current,
            elapsedMs: performance.now() - started,
            cancelling: isCancelled,
          },
        },
      })
    isCancelled = false
    send({ kind: "linesCleared", source: "run" })
    for (const [index, step] of STEPS.entries()) {
      if (isCancelled) {
        STEPS.slice(index).forEach((missed, offset) => {
          states[index + offset] = runStep(missed, "missed")
        })
        break
      }
      for (const line of outputOf(step)) {
        states[index] = { ...runStep(step, "running"), action: line.text }
        send({ kind: "lines", source: "run", step: step.id, lines: [line] })
        showRun(index, step.id)
        await new Promise((resolve) => setTimeout(resolve, LINE_MS))
      }
      states[index] = runStep(
        step,
        step.id === "dotnet" ? "failed" : "done",
        step.id === "dotnet" ? ["winget exited with code 1603"] : []
      )
      if (name === "close" && index === 1) {
        send({ kind: "closeRequested", interrupts: "run" })
      }
    }
    isRunning = false
    show({
      phase: { name: "finished", results: resultsOf(states, isCancelled) },
    })
  }

  const answers: Record<string, (args: Record<string, unknown>) => unknown> = {
    connect: ({ updates }) => {
      const channel = updates as { onmessage: (update: Update) => void }
      send = (update) => channel.onmessage(update)
      show({})
      if (name === "running" || name === "close") {
        void run()
      }
    },
    request_run: () => {
      if (name === "password") {
        return "passwordNeeded"
      }
      void run()
      return "started"
    },
    confirm_password: async ({ password }) => {
      await new Promise((resolve) => setTimeout(resolve, 600))
      if (password === "wrong") {
        throw "That password is wrong."
      }
      void run()
    },
    cancel_run: () => {
      isCancelled = true
    },
    open_terminal: ({ job }) => {
      terminalId += 1
      const isRun = job === "run"
      send({
        kind: "terminal",
        terminal: {
          id: terminalId,
          job: isRun ? "run" : "shell",
          title: isRun ? `${workspace.command} --plain` : "Shell",
          state: { name: "running" },
        },
      })
      return "done"
    },
    close_terminal: () => {
      send({ kind: "terminal", terminal: null })
      return "done"
    },
    // It only shows what is typed.
    connect_terminal: ({ output }) => {
      const channel = output as { onmessage: (bytes: ArrayBuffer) => void }
      print = (text) => channel.onmessage(new TextEncoder().encode(text).buffer)
      print("This terminal is made up.\r\n$ ")
    },
    type_in_terminal: ({ text }) =>
      print(String(text).replaceAll("\r", "\r\n$ ")),
    back_to_plan: () => show({ phase: { name: "planning" } }),
    restart_windows: () => {
      if (workspace.phase.name === "finished") {
        const results = {
          ...workspace.phase.results,
          restart: "scheduled" as const,
        }
        show({ phase: { name: "finished", results } })
      }
    },
    postpone_restart: () => {
      if (workspace.phase.name === "finished") {
        const results = {
          ...workspace.phase.results,
          restart: "settled" as const,
        }
        show({ phase: { name: "finished", results } })
      }
    },
    terminal_themes: () => [],
    app_settings: () => ({ checkInterval: "daily", autostart: "off" }),
    connect_popup: ({ overviews }) => {
      const channel = overviews as { onmessage: (overview: Overview) => void }
      channel.onmessage(OVERVIEW)
    },
  }

  mockWindows(name === "popup" ? "popup" : "main")
  mockIPC((command, args) =>
    answers[command]?.((args ?? {}) as Record<string, unknown>)
  )
}
