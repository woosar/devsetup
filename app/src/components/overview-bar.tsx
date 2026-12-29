import type * as React from "react"

import { useElapsed } from "@/hooks/use-elapsed"
import { formatElapsed } from "@/lib/format"
import type { Overview } from "@/lib/overview"
import { cn } from "@/lib/utils"

interface OverviewBarProps {
  overview: Overview
  /** null when nothing is going on. */
  progress: { done: number; total: number } | null
  /** The time of a run; it counts on while the run does. */
  time: { elapsedMs: number; isTicking: boolean } | null
  /** The buttons for what can be done now. */
  children: React.ReactNode
}

/** What happens now and what to do next. It stays in place through the whole setup. */
export function OverviewBar({
  overview,
  progress,
  time,
  children,
}: OverviewBarProps) {
  const ratio =
    progress === null || progress.total === 0
      ? 0
      : progress.done / progress.total
  return (
    <section className="relative shrink-0 border-b">
      <div className="flex min-h-22 items-center gap-6 px-6 py-4">
        <div className="min-w-0 flex-1" role="status">
          <h1
            key={overview.title}
            className={cn(
              "animate-in truncate text-xl leading-7 font-semibold tracking-tight duration-300 fade-in-0 slide-in-from-bottom-1",
              overview.isProblem && "text-destructive"
            )}
          >
            {overview.title}
          </h1>
          <p className="mt-0.5 line-clamp-3 text-sm whitespace-pre-line text-muted-foreground tabular-nums">
            {progress !== null && time !== null && (
              <>
                {progress.done} of {progress.total} steps ·{" "}
              </>
            )}
            {time !== null && (
              <>
                <Clock {...time} /> ·{" "}
              </>
            )}
            {overview.detail}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-2">{children}</div>
      </div>
      <div
        aria-hidden="true"
        className={cn(
          "absolute inset-x-0 -bottom-px h-0.5 origin-left bg-primary transition-[scale,opacity] duration-500 ease-out",
          progress === null && "opacity-0"
        )}
        style={{ scale: `${progress === null ? 1 : ratio} 1` }}
      />
    </section>
  )
}

function Clock({
  elapsedMs,
  isTicking,
}: {
  elapsedMs: number
  isTicking: boolean
}) {
  return isTicking ? (
    <TickingClock elapsedMs={elapsedMs} />
  ) : (
    <>{formatElapsed(elapsedMs)}</>
  )
}

function TickingClock({ elapsedMs }: { elapsedMs: number }) {
  return <>{formatElapsed(useElapsed(elapsedMs))}</>
}
