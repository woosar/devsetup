import type {
  Results,
  RunStep,
  Step,
  StepGroup,
  Tone,
  ToolRecord,
  Workspace,
} from "@/lib/protocol"

/** What stands in front of a row: the choice in the plan, the progress in a run. */
export type Mark =
  | "selected"
  | "deselected"
  | "off"
  | "queued"
  | "running"
  | "done"
  | "failed"
  | "missed"

/** One step in the list. The same row goes from plan to progress to result. */
export interface Row {
  id: string
  label: string
  group: StepGroup
  mark: Mark
  isPrerelease: boolean
  installed: string
  latest: string
  action: string
  tone: Tone
  records: readonly ToolRecord[]
  failures: readonly string[]
  /** Not part of the run, or left out by the filter. */
  isHidden: boolean
}

/** Which results are shown. */
export type Filter = "all" | "changed" | "failed" | "current" | "skipped"

export const FILTERS: readonly Filter[] = [
  "all",
  "changed",
  "failed",
  "current",
  "skipped",
]

const FILTER_TONES: Record<Exclude<Filter, "all">, readonly Tone[]> = {
  changed: ["changed", "update", "install"],
  failed: ["fail"],
  current: ["ok"],
  skipped: ["dim"],
}

/** How many tools each filter shows. */
export function countOf(filter: Filter, counts: Results["counts"]): number {
  return filter === "all"
    ? counts.changed + counts.failed + counts.current + counts.skipped
    : counts[filter]
}

/** The filter after `filter` that shows anything. */
export function nextFilter(filter: Filter, counts: Results["counts"]): Filter {
  const after = FILTERS.slice(FILTERS.indexOf(filter) + 1)
  return after.find((option) => countOf(option, counts) > 0) ?? "all"
}

export function filterKeeps(filter: Filter, record: ToolRecord): boolean {
  return filter === "all" || FILTER_TONES[filter].includes(record.tone)
}

export function rowsOf(workspace: Workspace, filter: Filter): Row[] {
  const { phase } = workspace
  if (phase.name === "planning") {
    const { check } = workspace
    return workspace.steps.map((step) =>
      check.state === "checking" ? checkRow(step, check.current) : planRow(step)
    )
  }
  const runSteps =
    phase.name === "running" ? phase.run.steps : phase.results.steps
  const byId = new Map(runSteps.map((step) => [step.id, step]))
  const kept = phase.name === "finished" ? filter : "all"
  return workspace.steps.map((step) => {
    const runStep = byId.get(step.id)
    return runStep === undefined
      ? { ...planRow(step), isHidden: true }
      : runRow(step, runStep, kept)
  })
}

function planRow(step: Step): Row {
  return {
    id: step.id,
    label: step.label,
    group: step.group,
    mark: step.choice,
    isPrerelease: step.track === "prerelease",
    installed: step.installed,
    latest: step.latest,
    action: step.action,
    tone: step.tone,
    records: step.records,
    failures: [],
    isHidden: false,
  }
}

/** During a check, only one step is at work; those after it wait. */
function checkRow(step: Step, current: string | null): Row {
  const row = planRow(step)
  if (step.id === current) {
    return { ...row, action: "checking…", tone: "running" }
  }
  return step.tone === "running"
    ? { ...row, action: "waiting", tone: "dim" }
    : row
}

function runRow(step: Step, runStep: RunStep, filter: Filter): Row {
  // Until the run knows better, the versions are those the check found.
  const isOpen = runStep.state === "queued" || runStep.state === "running"
  const { installed, latest } = isOpen ? step : runStep
  const records = runStep.records.filter((record) =>
    filterKeeps(filter, record)
  )
  const isKept =
    filter === "all" ||
    records.length > 0 ||
    (filter === "failed" && runStep.state === "failed")
  return {
    ...planRow(step),
    mark: runStep.state,
    installed,
    latest,
    action: runStep.action,
    tone: runStep.tone,
    records,
    failures: runStep.failures,
    isHidden: !isKept,
  }
}

/** Where the cursor goes, over the visible rows only. */
export function movedCursor(
  rows: readonly Row[],
  cursor: string | null,
  delta: 1 | -1
): string | null {
  const visible = rows.filter((row) => !row.isHidden)
  const index = visible.findIndex((row) => row.id === cursor)
  if (index < 0) {
    return visible[0]?.id ?? null
  }
  const target = Math.min(Math.max(index + delta, 0), visible.length - 1)
  return visible[target].id
}
