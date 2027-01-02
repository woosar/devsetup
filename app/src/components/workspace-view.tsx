import * as React from "react"
import { toast } from "sonner"

import { AppHeader } from "@/components/app-header"
import {
  PlanToolbar,
  ResultsToolbar,
  RunToolbar,
} from "@/components/list-toolbar"
import {
  LogPanel,
  type LogControls,
  type LogRange,
} from "@/components/log-panel"
import { FollowUps } from "@/components/notices"
import { OverviewActions } from "@/components/overview-actions"
import { OverviewBar } from "@/components/overview-bar"
import { PasswordDialog } from "@/components/password-dialog"
import { RestartDialog } from "@/components/run-dialogs"
import { RunSettings } from "@/components/run-settings"
import { SidePanel } from "@/components/side-panel"
import { CommandBar, LogBar } from "@/components/status-bar"
import { StepDetails } from "@/components/step-details"
import { StepList } from "@/components/step-list"
import { useShortcuts, type Shortcuts } from "@/hooks/use-shortcuts"
import {
  backToPlan,
  cancelRun,
  changeOption,
  checkSteps,
  requestQuit,
  requestRun,
  switchTrack,
  toggleAllSteps,
  toggleStep,
} from "@/lib/invocations"
import { overviewOf, stageOf } from "@/lib/overview"
import type { RunOption, RunScope, Source, Workspace } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"
import { movedCursor, nextFilter, rowsOf, type Filter } from "@/lib/rows"
import type { Transcripts } from "@/lib/screen-state"

const DRY_RUN = "--dry-run"

/** What the panel shows. During a run it is always the log. */
type Panel = { kind: "step"; step: string } | { kind: "settings" } | null

interface WorkspaceViewProps {
  workspace: Workspace
  transcripts: Readonly<Record<Source, Transcripts>>
  isPasswordNeeded: boolean
  onPasswordNeeded: () => void
  onPasswordAnswered: () => void
  onNewShell: () => void
  onRunInTerminal: () => void
  onShowShortcuts: () => void
}

/**
 * The one screen of the app: the steps, which go from plan to progress to
 * results in place, and the panel beside them. What is true comes from Rust;
 * only what the user looks at is kept here.
 */
export function WorkspaceView({
  workspace,
  transcripts,
  isPasswordNeeded,
  onPasswordNeeded,
  onPasswordAnswered,
  onNewShell,
  onRunInTerminal,
  onShowShortcuts,
}: WorkspaceViewProps) {
  const { phase, check, options, steps } = workspace
  const [panel, setPanel] = React.useState<Panel>(null)
  const [cursor, setCursor] = React.useState<string | null>(null)
  const [filter, setFilter] = React.useState<Filter>("all")
  const [logRange, setLogRange] = React.useState<LogRange>("step")
  // The step whose log was picked during a run; null follows the current one.
  const [logStep, setLogStep] = React.useState<string | null>(null)
  const log = React.useRef<LogControls>(null)

  // Each phase starts with a clean view.
  const [seenPhase, setSeenPhase] = React.useState(phase.name)
  if (seenPhase !== phase.name) {
    setSeenPhase(phase.name)
    setPanel(null)
    setFilter("all")
    setLogRange("step")
    setLogStep(null)
  }

  const rows = React.useMemo(
    () => rowsOf(workspace, filter),
    [workspace, filter]
  )
  const settings = options.filter((option) => option.step === null)
  const isPlanning = phase.name === "planning"
  const openStep = panel?.kind === "step" ? panel.step : null

  const closePanel = () => setPanel(null)
  const showStep = (step: string) => {
    setCursor(step)
    setPanel({ kind: "step", step })
  }
  const toggleSettings = () =>
    setPanel(panel?.kind === "settings" ? null : { kind: "settings" })

  const openRow = React.useCallback(
    (step: string) => {
      if (phase.name === "running") {
        setLogStep(step)
        setLogRange("step")
        return
      }
      setCursor(step)
      setPanel((open) =>
        open?.kind === "step" && open.step === step
          ? null
          : { kind: "step", step }
      )
    },
    [phase.name]
  )
  const toggleRow = React.useCallback((step: string) => {
    setCursor(step)
    reportErrors(toggleStep(step))
  }, [])

  const run = (scope: RunScope) =>
    reportErrors(
      requestRun(scope).then((start) => {
        if (start === "passwordNeeded") {
          onPasswordNeeded()
        }
      })
    )
  const toggleDryRun = () =>
    reportErrors(changeOption(DRY_RUN, { kind: "flip" }))

  const move = (delta: 1 | -1) => {
    const next = movedCursor(rows, cursor, delta)
    setCursor(next)
    // An open panel follows the cursor.
    if (panel?.kind === "step" && next !== null) {
      setPanel({ kind: "step", step: next })
    }
  }
  const toggleCursor = () => {
    const step = steps.find(({ id }) => id === cursor)
    if (step !== undefined && step.choice !== "off") {
      reportErrors(toggleStep(step.id))
    }
  }

  const navigation: Shortcuts = {
    ArrowUp: () => move(-1),
    k: () => move(-1),
    ArrowDown: () => move(1),
    j: () => move(1),
    ArrowRight: () => cursor !== null && showStep(cursor),
    l: () => cursor !== null && showStep(cursor),
    ArrowLeft: closePanel,
    h: closePanel,
    Escape: closePanel,
    q: () => (panel === null ? reportErrors(requestQuit()) : closePanel()),
  }
  const planKeys: Shortcuts = {
    ...navigation,
    " ": toggleCursor,
    a: () => reportErrors(toggleAllSteps()),
    p: () => cursor !== null && reportErrors(switchTrack(cursor)),
    d: toggleDryRun,
    r: () => reportErrors(checkSteps()),
    Enter: () => run("selected"),
    Tab: () => setPanel({ kind: "settings" }),
  }
  const runKeys: Shortcuts = {
    ArrowUp: () => log.current?.scrollBy("line", -1),
    k: () => log.current?.scrollBy("line", -1),
    ArrowDown: () => log.current?.scrollBy("line", 1),
    j: () => log.current?.scrollBy("line", 1),
    PageUp: () => log.current?.scrollBy("page", -1),
    PageDown: () => log.current?.scrollBy("page", 1),
    f: () => {
      setLogStep(null)
      log.current?.toggleFollowing()
    },
    Tab: () => setLogRange(logRange === "all" ? "step" : "all"),
    c: () => reportErrors(cancelRun()),
    q: () => toast.info("A run is in progress. C stops it after this step."),
  }
  const resultKeys: Shortcuts = {
    ...navigation,
    f: () =>
      phase.name === "finished" &&
      setFilter(nextFilter(filter, phase.results.counts)),
    r: () => run("failed"),
    b: () => reportErrors(backToPlan()),
  }
  useShortcuts(
    { planning: planKeys, running: runKeys, finished: resultKeys }[phase.name]
  )

  const progress =
    phase.name === "running"
      ? { done: phase.run.done, total: phase.run.steps.length }
      : isPlanning && check.state === "checking"
        ? { done: check.done, total: check.total }
        : null
  const time =
    phase.name === "running"
      ? { elapsedMs: phase.run.elapsedMs, isTicking: true }
      : phase.name === "finished"
        ? { elapsedMs: phase.results.elapsedMs, isTicking: false }
        : null

  const toolbar =
    phase.name === "running" ? (
      <RunToolbar run={phase.run} />
    ) : phase.name === "finished" ? (
      <ResultsToolbar
        results={phase.results}
        filter={filter}
        onFilter={setFilter}
      />
    ) : (
      <PlanToolbar
        counts={workspace.counts}
        total={steps.filter((step) => step.choice !== "off").length}
        onToggleAll={() => reportErrors(toggleAllSteps())}
      />
    )

  const renderPanel = () => {
    if (phase.name === "running") {
      return (
        <LogPanel
          ref={log}
          steps={phase.run.steps}
          step={logStep ?? phase.run.current}
          range={logRange}
          onRange={setLogRange}
          transcripts={transcripts.run}
        />
      )
    }
    if (panel?.kind === "settings") {
      return <RunSettings options={settings} onClose={closePanel} />
    }
    const step = steps.find(({ id }) => id === openStep)
    if (step === undefined) {
      return null
    }
    const result =
      phase.name === "finished"
        ? phase.results.steps.find(({ id }) => id === step.id)
        : undefined
    return (
      <StepDetails
        key={step.id}
        step={step}
        records={isPlanning ? step.records : (result?.records ?? [])}
        pieces={transcripts[isPlanning ? "check" : "run"][step.id] ?? []}
        options={
          isPlanning ? options.filter((option) => option.step === step.id) : []
        }
        isResult={!isPlanning}
        onClose={closePanel}
      />
    )
  }

  return (
    <>
      <AppHeader
        platform={workspace.platform}
        stage={stageOf(workspace)}
        changedSettings={settings.filter(isChanged).length}
        isSettingsOpen={panel?.kind === "settings"}
        onToggleSettings={isPlanning ? toggleSettings : null}
        onNewShell={onNewShell}
        onShowShortcuts={onShowShortcuts}
      />
      <OverviewBar
        overview={overviewOf(workspace)}
        progress={progress}
        time={time}
      >
        <OverviewActions
          workspace={workspace}
          onRun={run}
          onToggleDryRun={toggleDryRun}
        />
      </OverviewBar>
      {phase.name === "finished" && phase.results.followUps.length > 0 && (
        <FollowUps followUps={phase.results.followUps} />
      )}
      <main className="relative flex min-h-0 flex-1">
        <StepList
          rows={rows}
          filter={filter}
          cursor={phase.name === "running" ? null : cursor}
          open={phase.name === "running" ? logStep : openStep}
          onToggle={isPlanning ? toggleRow : null}
          onOpen={openRow}
          toolbar={toolbar}
        />
        <SidePanel
          isOpen={phase.name === "running" || panel !== null}
          size={phase.name === "running" ? "log" : "details"}
          label={phase.name === "running" ? "Log" : "Details"}
        >
          {renderPanel()}
        </SidePanel>
      </main>
      {isPlanning && (
        <CommandBar
          command={workspace.command}
          canRun={check.state !== "checking" && workspace.counts.selected > 0}
          onRunInTerminal={onRunInTerminal}
        />
      )}
      {phase.name === "finished" && phase.results.log !== null && (
        <LogBar log={phase.results.log} />
      )}
      <PasswordDialog isOpen={isPasswordNeeded} onClose={onPasswordAnswered} />
      <RestartDialog
        results={phase.name === "finished" ? phase.results : null}
        onLater={() => toast.info("Restart Windows before you use WSL.")}
      />
    </>
  )
}

/** Whether an option of the whole run differs from its default. */
function isChanged({ value }: RunOption): boolean {
  switch (value.kind) {
    case "flag":
      return value.on
    case "text":
      return value.now !== value.default && value.now !== ""
    case "choice":
      return false
  }
}
