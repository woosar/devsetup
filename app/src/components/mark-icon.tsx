import { Check, Minus, X } from "lucide-react"

import type { Mark } from "@/lib/rows"
import { cn } from "@/lib/utils"

const MARK_LABELS: Record<Mark, string> = {
  selected: "selected",
  deselected: "left out",
  off: "off",
  queued: "queued",
  running: "running",
  done: "done",
  failed: "failed",
  missed: "not run",
}

/** The checkbox of the plan, which turns into the progress of the step. */
export function MarkIcon({ mark }: { mark: Mark }) {
  return (
    <span
      role="img"
      aria-label={MARK_LABELS[mark]}
      className="grid size-4 place-items-center"
    >
      <span
        key={mark}
        className="grid animate-in place-items-center duration-200 fade-in-0 zoom-in-75"
      >
        <MarkShape mark={mark} />
      </span>
    </span>
  )
}

function MarkShape({ mark }: { mark: Mark }) {
  const box = "grid size-4 place-items-center rounded-[4px] [&_svg]:size-3"
  switch (mark) {
    case "selected":
      return (
        <span className={cn(box, "bg-primary text-primary-foreground")}>
          <Check strokeWidth={3} />
        </span>
      )
    case "deselected":
      return <span className={cn(box, "border border-input bg-input/20")} />
    case "off":
      return (
        <span className={cn(box, "text-muted-foreground/60")}>
          <Minus />
        </span>
      )
    case "queued":
      return <span className="size-1.5 rounded-full bg-muted-foreground/50" />
    case "running":
      return (
        <span className="size-3.5 animate-spin rounded-full border-2 border-primary/25 border-t-primary" />
      )
    case "done":
      return <Check strokeWidth={2.5} className="size-4 text-positive" />
    case "failed":
      return <X strokeWidth={2.5} className="size-4 text-destructive" />
    case "missed":
      return <Minus className="size-3.5 text-muted-foreground/60" />
  }
}
