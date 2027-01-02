import { mockIPC, clearMocks } from "@tauri-apps/api/mocks"
import { cleanup, render, screen, waitFor } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest"

import { App } from "@/App"
import { ThemeProvider } from "@/components/theme-provider"
import { PLAN, runStep, SCENES, STEPS } from "@/dev/scenes"
import type { TerminalInfo, Update, Workspace } from "@/lib/protocol"

// jsdom can't measure characters, which the real one needs.
vi.mock("@/components/terminal-screen", () => ({ TerminalScreen: () => null }))

/** What the window asked Rust for, except the connection. */
let calls: { command: string; args: unknown }[]
let answers: Record<string, () => unknown>
let send: (update: Update) => void

beforeAll(() => {
  // jsdom draws nothing, so it lacks what belongs to drawing.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  )
  Element.prototype.scrollIntoView = () => undefined
  window.matchMedia = (query) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }) as unknown as MediaQueryList
})

beforeEach(() => {
  calls = []
  answers = {
    request_run: () => "started",
    terminal_themes: () => [],
    app_settings: () => ({ checkInterval: "daily", autostart: "off" }),
  }
})

afterEach(() => {
  cleanup()
  clearMocks()
})

async function open(workspace: Workspace) {
  mockIPC((command, args) => {
    if (command === "connect") {
      const { updates } = args as unknown as {
        updates: { onmessage: (update: Update) => void }
      }
      send = (update) => updates.onmessage(update)
      send({ kind: "workspace", workspace })
      return undefined
    }
    calls.push({ command, args })
    return answers[command]?.()
  })
  render(
    <ThemeProvider>
      <App />
    </ThemeProvider>
  )
  await screen.findByRole("heading", { level: 1, hidden: true })
  return userEvent.setup()
}

const RUNNING: Workspace = {
  ...PLAN,
  phase: {
    name: "running",
    run: {
      dryRun: false,
      steps: STEPS.map((step) => runStep(step, "queued")),
      done: 0,
      current: null,
      elapsedMs: 0,
      cancelling: false,
    },
  },
}

test("the keys of the text screen work", async () => {
  const user = await open(PLAN)
  await user.keyboard("j {ArrowDown}A{Enter}")
  expect(calls).toEqual([
    { command: "toggle_step", args: { step: "git" } },
    { command: "toggle_all_steps", args: {} },
    { command: "request_run", args: { scope: "selected" } },
  ])
})

test("keys do nothing else while typing in a field", async () => {
  const user = await open(PLAN)
  await user.click(screen.getByRole("option", { name: /Node.js/ }))
  const field = await screen.findByLabelText("Version")
  await user.clear(field)
  await user.type(field, "drab 22{Enter}")
  expect(calls).toEqual([
    {
      command: "change_option",
      args: {
        option: "--node-version",
        edit: { kind: "text", text: "drab 22" },
      },
    },
  ])
})

test("a refused value says why and stays in the field", async () => {
  const user = await open(PLAN)
  answers.change_option = () => {
    throw "use latest, lts or a version"
  }
  await user.click(screen.getByRole("option", { name: /Node.js/ }))
  const field = await screen.findByLabelText<HTMLInputElement>("Version")
  await user.clear(field)
  await user.type(field, "newest{Enter}")
  await screen.findByText("use latest, lts or a version")
  expect(field.value).toBe("newest")
})

test("nothing can run during a check", async () => {
  await open({
    ...PLAN,
    check: { state: "checking", current: "uv", done: 4, total: 11 },
  })
  const button = screen.getByRole<HTMLButtonElement>("button", {
    name: "Wait for the check",
  })
  expect(button.disabled).toBe(true)
})

test("the password goes to sudo once and leaves the field at once", async () => {
  const user = await open(PLAN)
  answers.request_run = () => "passwordNeeded"
  answers.confirm_password = () => {
    throw "That password is wrong."
  }
  await user.click(screen.getByRole("button", { name: "Run 11 steps" }))
  const field = await screen.findByLabelText<HTMLInputElement>("Password")
  await user.type(field, "hunter2{Enter}")
  expect(field.value).toBe("")
  await screen.findByText("That password is wrong.")
  expect(document.body.innerHTML).not.toContain("hunter2")

  answers.confirm_password = () => undefined
  await user.type(field, "correct{Enter}")
  await waitFor(() => expect(screen.queryByLabelText("Password")).toBeNull())
  const passwords = calls.filter((call) => call.command === "confirm_password")
  expect(passwords.map((call) => call.args)).toEqual([
    { password: "hunter2" },
    { password: "correct" },
  ])
})

test("cancelling the password drops the run that waits for it", async () => {
  const user = await open(PLAN)
  answers.request_run = () => "passwordNeeded"
  await user.click(screen.getByRole("button", { name: "Run 11 steps" }))
  await screen.findByLabelText("Password")
  await user.click(screen.getByRole("button", { name: "Cancel" }))
  await waitFor(() => expect(screen.queryByLabelText("Password")).toBeNull())
  expect(calls.at(-1)).toEqual({ command: "refuse_password", args: {} })
})

test("closing during a run asks first, and Enter keeps it running", async () => {
  const user = await open(RUNNING)
  send({ kind: "closeRequested", interrupts: "run" })
  await screen.findByRole("alertdialog")
  await user.keyboard("{Enter}")
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  expect(calls).toEqual([])

  send({ kind: "closeRequested", interrupts: "run" })
  await user.click(await screen.findByRole("button", { name: "Quit now" }))
  expect(calls.map((call) => call.command)).toEqual(["quit"])
})

const TERMINAL: TerminalInfo = {
  id: 1,
  job: "run",
  title: "devsetup --plain",
  state: { name: "running" },
}

test("quitting asks while something runs in the terminal", async () => {
  const user = await open(PLAN)
  await user.keyboard("q")
  expect(calls.map((call) => call.command)).toEqual(["request_quit"])

  send({ kind: "terminal", terminal: TERMINAL })
  send({ kind: "closeRequested", interrupts: "terminal" })
  const dialog = await screen.findByRole("alertdialog")
  expect(dialog.textContent).toContain("The terminal is still in use")
  expect(dialog.textContent).not.toContain("Stop after this step")

  send({
    kind: "terminal",
    terminal: { ...TERMINAL, state: { name: "ended", code: 1 } },
  })
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  screen.getByText("Ended with exit code 1")
})

test("a busy terminal is only replaced after a question", async () => {
  const user = await open(PLAN)
  send({ kind: "terminal", terminal: TERMINAL })
  answers.open_terminal = () => "busy"
  await user.click(screen.getByRole("button", { name: "Run in terminal" }))
  await user.click(await screen.findByRole("button", { name: "Keep it" }))
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  expect(calls).toEqual([
    { command: "open_terminal", args: { job: "run", ifBusy: "ask" } },
  ])

  await user.click(screen.getByRole("button", { name: "Run in terminal" }))
  answers.open_terminal = () => "done"
  await user.click(await screen.findByRole("button", { name: "End it" }))
  expect(calls.at(-1)).toEqual({
    command: "open_terminal",
    args: { job: "run", ifBusy: "end" },
  })
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
})

test("the app waits for a run in the terminal", async () => {
  await open({ ...PLAN, staleBecause: "ranInTerminal", runsInTerminal: true })
  screen.getByRole("heading", { level: 1, name: "Running in the terminal" })
  const isDisabled = (name: string) =>
    screen.getByRole<HTMLButtonElement>("button", { name }).disabled
  expect(isDisabled("Check again")).toBe(true)
  expect(isDisabled("Run 11 steps")).toBe(true)
})

test("q does not quit during a run", async () => {
  const user = await open(RUNNING)
  await user.keyboard("qc")
  expect(calls.map((call) => call.command)).toEqual(["cancel_run"])
})

test("the restart waits for an answer, and l means later", async () => {
  const user = await open(SCENES.restart)
  await screen.findByRole("alertdialog")
  await user.keyboard("l")
  expect(calls.map((call) => call.command)).toEqual(["postpone_restart"])
})

test("a scheduled restart can't be answered again", async () => {
  const { phase } = SCENES.restart
  if (phase.name !== "finished") {
    throw new Error("the scene has results")
  }
  await open({
    ...SCENES.restart,
    phase: { ...phase, results: { ...phase.results, restart: "scheduled" } },
  })
  const dialog = await screen.findByRole("alertdialog")
  expect(dialog.textContent).toContain("Windows restarts in 15 seconds")
  expect(dialog.querySelector("button")).toBeNull()
})

test("failed steps show why and can run again", async () => {
  const user = await open(SCENES.failures)
  expect(screen.getAllByText("winget exited with code 1603")).toHaveLength(2)
  await user.keyboard("r")
  expect(calls).toEqual([{ command: "request_run", args: { scope: "failed" } }])
})

test("a system without steps gets its own page", async () => {
  await open(SCENES.unsupported)
  screen.getByText("Not supported yet")
  screen.getByText("unsupported operating system: macos")
})

test("the shortcut sheet opens with its key", async () => {
  const user = await open(PLAN)
  await user.keyboard("?")
  await screen.findByText("Keyboard shortcuts")
})

test("an update from the tray can ask for the password", async () => {
  const user = await open(PLAN)
  send({ kind: "passwordNeeded" })
  await user.type(await screen.findByLabelText("Password"), "correct{Enter}")
  await waitFor(() => expect(screen.queryByLabelText("Password")).toBeNull())
  expect(calls).toEqual([
    { command: "confirm_password", args: { password: "correct" } },
  ])
})

test("a refusal from the tray says why", async () => {
  await open(PLAN)
  send({ kind: "refused", reason: "wait until the check finishes" })
  await screen.findByText("Wait until the check finishes")
})

test("the app's own settings are in the run settings", async () => {
  const user = await open(PLAN)
  await user.keyboard("{Tab}")
  await user.click(await screen.findByRole("radio", { name: "Weekly" }))
  await user.click(screen.getByRole("switch", { name: /Start at sign-in/ }))
  expect(calls.slice(1)).toEqual([
    { command: "set_check_interval", args: { interval: "weekly" } },
    { command: "set_autostart", args: { autostart: "on" } },
  ])
  expect(
    screen.getByRole<HTMLInputElement>("radio", { name: "Weekly" }).dataset
      .state
  ).toBe("checked")
})
