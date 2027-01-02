import * as React from "react"
import { ArrowLeft, RefreshCw, RotateCcw, Square } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Switch } from "@/components/ui/switch"
import { backToPlan, cancelRun, checkSteps } from "@/lib/invocations"
import { plural } from "@/lib/format"
import type { RunScope, Workspace } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"
import { cn } from "@/lib/utils"

interface OverviewActionsProps {
  workspace: Workspace
  onRun: (scope: RunScope) => void
  onToggleDryRun: () => void
}

/** What can be done now, the main thing on the right. */
export function OverviewActions({
  workspace,
  onRun,
  onToggleDryRun,
}: OverviewActionsProps) {
  const { phase } = workspace
  switch (phase.name) {
    case "planning":
      return (
        <PlanActions
          workspace={workspace}
          onRun={onRun}
          onToggleDryRun={onToggleDryRun}
        />
      )
    case "running":
      return (
        <Button
          variant="outline"
          size="lg"
          disabled={phase.run.cancelling}
          onClick={() => reportErrors(cancelRun())}
        >
          <Square />
          {phase.run.cancelling
            ? "Stopping after this step"
            : "Stop after this step"}
        </Button>
      )
    case "finished":
      return (
        <>
          <Button
            variant="outline"
            size="lg"
            onClick={() => reportErrors(backToPlan())}
          >
            <ArrowLeft />
            Back to the plan
          </Button>
          {phase.results.canRetry && (
            <Button size="lg" onClick={() => onRun("failed")}>
              <RotateCcw />
              Run failed steps again
            </Button>
          )}
        </>
      )
  }
}

function PlanActions({
  workspace,
  onRun,
  onToggleDryRun,
}: OverviewActionsProps) {
  const { check, staleBecause, counts, dryRun, runsInTerminal } = workspace
  const switchId = React.useId()
  const isChecking = check.state === "checking"
  const steps = plural(counts.selected, "step")
  return (
    <>
      <label
        htmlFor={switchId}
        className="mr-2 flex items-center gap-2 text-sm text-muted-foreground"
      >
        <Switch
          id={switchId}
          checked={dryRun}
          onCheckedChange={onToggleDryRun}
        />
        Dry run
      </label>
      <Button
        variant="outline"
        size="lg"
        disabled={isChecking || runsInTerminal}
        onClick={() => reportErrors(checkSteps())}
        className={cn(
          staleBecause !== null &&
            !isChecking &&
            !runsInTerminal &&
            "text-warning"
        )}
      >
        <RefreshCw className={cn(isChecking && "animate-spin")} />
        {staleBecause !== null ? "Check again" : "Check"}
      </Button>
      <Button
        size="lg"
        disabled={isChecking || runsInTerminal || counts.selected === 0}
        onClick={() => onRun("selected")}
        className="min-w-36"
      >
        {isChecking
          ? "Wait for the check"
          : dryRun
            ? `Dry-run ${steps}`
            : `Run ${steps}`}
      </Button>
    </>
  )
}
