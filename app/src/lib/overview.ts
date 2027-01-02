import { plural } from "@/lib/format"
import type { Results, Workspace } from "@/lib/protocol"
import { stepName } from "@/lib/steps"

/** Where the guided setup stands. */
export const STAGES = ["Check", "Choose", "Install", "Restart", "Done"] as const
export type Stage = (typeof STAGES)[number]

export function stageOf(workspace: Workspace): Stage {
  const { phase, check } = workspace
  switch (phase.name) {
    case "planning":
      return check.state === "checking" ? "Check" : "Choose"
    case "running":
      return "Install"
    case "finished":
      return phase.results.restart === "settled" ? "Done" : "Restart"
  }
}

/** What happens now, and what to do next. */
export interface Overview {
  title: string
  detail: string
  isProblem: boolean
}

export function overviewOf(workspace: Workspace): Overview {
  const { phase } = workspace
  switch (phase.name) {
    case "planning":
      return planOverview(workspace)
    case "running": {
      const { run } = phase
      const verb = run.dryRun ? "Dry run" : "Installing"
      const title =
        run.current === null ? verb : `${verb}: ${stepName(run.current)}`
      const detail = run.cancelling
        ? "Stopping after this step."
        : run.dryRun
          ? "Nothing is installed or changed."
          : "Keep the app open until it is through."
      return { title, detail, isProblem: false }
    }
    case "finished":
      return resultsOverview(phase.results)
  }
}

function planOverview(workspace: Workspace): Overview {
  const { check, staleBecause, counts, steps } = workspace
  const calm = (title: string, detail: string): Overview => ({
    title: workspace.resumed ? `Welcome back. ${title}` : title,
    detail,
    isProblem: false,
  })
  if (workspace.runsInTerminal) {
    return calm(
      "Running in the terminal",
      "You can check and run here again once it is through."
    )
  }
  switch (check.state) {
    case "checking":
      return calm(
        "Checking your tools",
        check.current === null
          ? "A dry run of every step. Nothing changes."
          : `${check.done} of ${check.total} · ${stepName(check.current)}`
      )
    case "failed":
      return {
        title: "The check failed",
        detail: check.error,
        isProblem: true,
      }
    case "notChecked":
      return calm("Not checked yet", "Check to see what each step would do.")
    case "done":
      if (staleBecause !== null) {
        return calm(
          staleBecause === "optionsChanged"
            ? "Options changed"
            : "Ran in the terminal",
          "Check again to see what a run would do now."
        )
      }
      if (counts.selected === 0) {
        return calm("Nothing selected", "Select the steps you want to run.")
      }
      return calm(
        planTitle(workspace),
        `${counts.selected} of ${steps.length} steps selected`
      )
  }
}

function planTitle({ counts }: Workspace): string {
  const parts = [
    counts.failed > 0 && plural(counts.failed, "problem"),
    counts.update > 0 && plural(counts.update, "update"),
    counts.install > 0 && `${counts.install} to install`,
  ].filter((part) => part !== false)
  return parts.length === 0 ? "Everything is up to date" : parts.join(", ")
}

function resultsOverview(results: Results): Overview {
  const overview = outcomeOf(results)
  return {
    ...overview,
    detail: `Exit code ${results.exitCode} · ${overview.detail}`,
  }
}

function outcomeOf(results: Results): Overview {
  const { counts, dryRun, error, cancelled } = results
  if (error !== null) {
    return {
      title: "devsetup could not run",
      detail: error,
      isProblem: true,
    }
  }
  const failed = results.steps.filter((step) => step.state === "failed").length
  const missed = results.steps.filter((step) => step.state === "missed").length
  const tools =
    counts.changed === 0 ? "Nothing" : plural(counts.changed, "tool")
  const changed = `${tools} ${dryRun ? "would change" : "changed"}`
  const run = dryRun ? "Dry run" : "Run"
  if (cancelled) {
    return {
      title: `${run} stopped`,
      detail: `${plural(missed, "step")} did not run. ${changed}.`,
      isProblem: failed > 0,
    }
  }
  return failed > 0
    ? {
        title: `${plural(failed, "step")} failed`,
        detail: `${changed}. The failed steps say why.`,
        isProblem: true,
      }
    : { title: `${run} finished`, detail: `${changed}.`, isProblem: false }
}
