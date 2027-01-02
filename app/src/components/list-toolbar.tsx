import { Check, Minus } from "lucide-react"

import type { PlanCounts, Results, Run } from "@/lib/protocol"
import { countOf, FILTERS, type Filter } from "@/lib/rows"
import { cn } from "@/lib/utils"

/** Selects all or none, with what the selected steps add up to. */
export function PlanToolbar({
  counts,
  total,
  onToggleAll,
}: {
  counts: PlanCounts
  total: number
  onToggleAll: () => void
}) {
  const totals = [
    { count: counts.failed, label: "with problems", tone: "text-destructive" },
    { count: counts.update, label: "to update", tone: "text-warning" },
    { count: counts.install, label: "to install", tone: "text-primary" },
    { count: counts.current, label: "current", tone: "text-positive" },
  ].filter(({ count }) => count > 0)
  const isNone = counts.selected === 0
  const checked = isNone ? false : counts.selected === total || "mixed"
  return (
    <div className="flex min-w-0 flex-1 items-center justify-between gap-4 text-[0.8rem]">
      <button
        type="button"
        role="checkbox"
        aria-checked={checked}
        onClick={onToggleAll}
        className="flex items-center gap-3 rounded-md py-1 pr-2 whitespace-nowrap outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <span className="grid w-7 place-items-center">
          <span
            className={cn(
              "grid size-4 place-items-center rounded-[4px] transition-colors [&_svg]:size-3",
              isNone
                ? "border border-input bg-input/20"
                : "bg-primary text-primary-foreground"
            )}
          >
            {checked === true && <Check strokeWidth={3} />}
            {checked === "mixed" && <Minus strokeWidth={3} />}
          </span>
        </span>
        {isNone ? "Select all" : `${counts.selected} selected`}
      </button>
      <ul className="flex items-center gap-4 pr-2 whitespace-nowrap text-muted-foreground">
        {totals.map(({ count, label, tone }) => (
          <li key={label}>
            <span className={cn("font-semibold tabular-nums", tone)}>
              {count}
            </span>{" "}
            {label}
          </li>
        ))}
      </ul>
    </div>
  )
}

/** How far the run is. */
export function RunToolbar({ run }: { run: Run }) {
  const running = run.current === null ? 0 : 1
  const queued = Math.max(run.steps.length - run.done - running, 0)
  return (
    <p className="px-2 text-[0.8rem] text-muted-foreground tabular-nums">
      {run.done} done · {running} running · {queued} queued
    </p>
  )
}

const FILTER_LABELS: Record<Filter, string> = {
  all: "All",
  changed: "Changed",
  failed: "Failed",
  current: "Up to date",
  skipped: "Skipped",
}

/** The counters of the results, each of which shows only its own. */
export function ResultsToolbar({
  results,
  filter,
  onFilter,
}: {
  results: Results
  filter: Filter
  onFilter: (filter: Filter) => void
}) {
  const { counts, dryRun } = results
  return (
    <div role="group" aria-label="Show" className="flex gap-1">
      {FILTERS.map((option) => {
        const count = countOf(option, counts)
        const label =
          option === "changed" && dryRun
            ? "Would change"
            : FILTER_LABELS[option]
        return (
          <button
            key={option}
            type="button"
            aria-pressed={filter === option}
            disabled={count === 0 && filter !== option}
            onClick={() => onFilter(option)}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[0.8rem] whitespace-nowrap text-muted-foreground transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50 enabled:hover:text-foreground disabled:opacity-45",
              filter === option && "bg-accent text-foreground"
            )}
          >
            {label}
            <span
              className={cn(
                "font-semibold tabular-nums",
                option === "failed" && count > 0 && "text-destructive",
                option === "changed" && count > 0 && "text-positive"
              )}
            >
              {count}
            </span>
          </button>
        )
      })}
    </div>
  )
}
