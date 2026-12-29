import { expect, test } from "vitest"

import { PLAN, SCENES } from "@/dev/scenes"
import type { Workspace } from "@/lib/protocol"
import { movedCursor, nextFilter, rowsOf } from "@/lib/rows"

const visible = (workspace: Workspace, filter: "all" | "failed" = "all") =>
  rowsOf(workspace, filter)
    .filter((row) => !row.isHidden)
    .map((row) => row.id)

test("every phase has the same rows in the same order", () => {
  const ids = rowsOf(PLAN, "all").map((row) => row.id)
  for (const scene of [SCENES.failures, SCENES.cancelled, SCENES.broken]) {
    expect(rowsOf(scene, "all").map((row) => row.id)).toEqual(ids)
  }
})

test("steps outside the run are hidden", () => {
  expect(visible(SCENES.broken)).toEqual([])
  expect(visible(SCENES.cancelled)).toHaveLength(PLAN.steps.length)
})

test("a filter keeps only its results", () => {
  expect(visible(SCENES.failures, "failed")).toEqual(["dotnet", "protobuf"])
  expect(visible(SCENES.done, "failed")).toEqual([])
})

test("the next filter is one that shows something", () => {
  const counts = { changed: 0, failed: 2, current: 3, skipped: 0 }
  expect(nextFilter("all", counts)).toBe("failed")
  expect(nextFilter("failed", counts)).toBe("current")
  expect(nextFilter("current", counts)).toBe("all")
})

test("a check works on one step, and the others wait", () => {
  const waiting = PLAN.steps.map((step, index) =>
    index === 0
      ? step
      : { ...step, action: "checking…", tone: "running" as const }
  )
  const check = { state: "checking", current: "build", done: 1 } as const
  const rows = rowsOf(
    { ...PLAN, steps: waiting, check: { ...check, total: 11 } },
    "all"
  )
  expect(rows.slice(0, 3).map((row) => row.action)).toEqual([
    "update",
    "checking…",
    "waiting",
  ])
})

test("a queued step still shows what the check found", () => {
  const [git] = PLAN.steps
  const queued = {
    ...git,
    state: "queued" as const,
    installed: "",
    latest: "",
    action: "queued",
    failures: [],
  }
  const run = {
    dryRun: true,
    steps: [queued],
    done: 0,
    current: null,
    elapsedMs: 0,
    cancelling: false,
  }
  const [row] = rowsOf({ ...PLAN, phase: { name: "running", run } }, "all")
  expect(row).toMatchObject({
    installed: git.installed,
    latest: git.latest,
    action: "queued",
  })
})

test("the cursor skips hidden rows and stops at the ends", () => {
  const rows = rowsOf(SCENES.failures, "failed")
  expect(movedCursor(rows, null, 1)).toBe("dotnet")
  expect(movedCursor(rows, "dotnet", 1)).toBe("protobuf")
  expect(movedCursor(rows, "protobuf", 1)).toBe("protobuf")
  expect(movedCursor(rows, "dotnet", -1)).toBe("dotnet")
  expect(movedCursor([], null, 1)).toBeNull()
})
