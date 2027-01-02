import { clearMocks, mockIPC } from "@tauri-apps/api/mocks"
import { cleanup, render, screen } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, expect, test } from "vitest"

import { OVERVIEW } from "@/dev/scenes"
import type { Overview } from "@/lib/protocol"
import { TrayPopup } from "@/TrayPopup"

let calls: string[]

afterEach(() => {
  cleanup()
  clearMocks()
})

async function open(overview: Overview) {
  calls = []
  mockIPC((command, args) => {
    if (command === "connect_popup") {
      const { overviews } = args as unknown as {
        overviews: { onmessage: (overview: Overview) => void }
      }
      overviews.onmessage(overview)
      return
    }
    calls.push(command)
  })
  render(<TrayPopup />)
  await screen.findByRole("heading", { level: 1 })
  return userEvent.setup()
}

test("the popup lists every tool and updates the outdated ones", async () => {
  const user = await open(OVERVIEW)
  const rows = screen.getAllByRole("listitem").map((row) => row.textContent)
  expect(rows).toEqual([
    "Git2.51.0 → 2.52.0",
    "Node.js26.0.0",
    "Podmannot installed",
    "uv0.9.8",
  ])
  screen.getByText(/^Last check: \d/)
  await user.click(screen.getByRole("button", { name: "Update (1)" }))
  await user.click(screen.getByRole("button", { name: "Open devsetup" }))
  expect(calls).toEqual(["update_tools", "open_window"])
})

test("nothing can be updated during a run or without an update", async () => {
  await open({ ...OVERVIEW, activity: "running" })
  const isDisabled = (name: string) =>
    screen.getByRole<HTMLButtonElement>("button", { name }).disabled
  expect(isDisabled("Update (1)")).toBe(true)
  cleanup()
  await open({ ...OVERVIEW, updates: 0 })
  expect(isDisabled("None selected")).toBe(true)
  cleanup()
  await open({ ...OVERVIEW, updates: 0, tools: [] })
  expect(isDisabled("No updates")).toBe(true)
})
