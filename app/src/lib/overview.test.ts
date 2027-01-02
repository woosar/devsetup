import { expect, test } from "vitest"

import { PLAN, SCENES } from "@/dev/scenes"
import { overviewOf, stageOf } from "@/lib/overview"

test("the plan says what a run would come to", () => {
  expect(overviewOf(PLAN).title).toBe("3 updates, 3 to install")
  const counts = { ...PLAN.counts, update: 0, install: 0 }
  expect(overviewOf({ ...PLAN, counts }).title).toBe("Everything is up to date")
  expect(overviewOf(SCENES.stale).title).toBe("Options changed")
  expect(overviewOf(SCENES.resumed).title).toMatch(/^Welcome back/)
})

test("the results say what went wrong", () => {
  expect(overviewOf(SCENES.failures)).toMatchObject({
    title: "2 steps failed",
    isProblem: true,
  })
  expect(overviewOf(SCENES.cancelled)).toMatchObject({
    title: "Run stopped",
    isProblem: false,
  })
  expect(overviewOf(SCENES.broken).detail).toBe(
    "Exit code 1 · do not run devsetup with sudo"
  )
})

test("the setup is done once the restart is answered", () => {
  expect(stageOf(PLAN)).toBe("Choose")
  expect(stageOf(SCENES.restart)).toBe("Restart")
  expect(stageOf(SCENES.done)).toBe("Done")
})

test("a run in the terminal makes the check out of date", () => {
  const workspace = { ...SCENES.plan, staleBecause: "ranInTerminal" as const }
  expect(overviewOf(workspace).title).toBe("Ran in the terminal")
  expect(overviewOf({ ...workspace, runsInTerminal: true }).title).toBe(
    "Running in the terminal"
  )
})
