import * as React from "react"
import { ChevronRight } from "lucide-react"

import { MarkIcon } from "@/components/mark-icon"
import { RecordList } from "@/components/record-list"
import { Versions } from "@/components/versions"
import type { Filter, Row } from "@/lib/rows"
import { stepName } from "@/lib/steps"
import { TONE_DOT, TONE_TEXT } from "@/lib/tones"
import { cn } from "@/lib/utils"

interface StepRowProps {
  row: Row
  filter: Filter
  isCursor: boolean
  /** Its details or its log are in the panel. */
  isOpen: boolean
  /** null outside the plan, where there is nothing to choose. */
  onToggle: ((id: string) => void) | null
  onOpen: (id: string) => void
}

/** One step, from the plan through its progress to its results. */
export const StepRow = React.memo(function StepRow({
  row,
  filter,
  isCursor,
  isOpen,
  onToggle,
  onOpen,
}: StepRowProps) {
  const { mark, tone } = row
  const element = React.useRef<HTMLDivElement>(null)
  const isQuiet = mark === "deselected" || mark === "off" || mark === "missed"
  const showsParts = mark === "failed" || filter !== "all"

  React.useEffect(() => {
    if (isCursor || mark === "running") {
      element.current?.scrollIntoView({ block: "nearest", behavior: "smooth" })
    }
  }, [isCursor, mark])

  return (
    <Collapsible isHidden={row.isHidden}>
      <div
        ref={element}
        id={rowElementId(row.id)}
        role="option"
        aria-selected={onToggle === null ? isOpen : mark === "selected"}
        onClick={() => onOpen(row.id)}
        className={cn(
          "group mx-2 grid scroll-my-10 grid-cols-[1.75rem_minmax(0,1fr)_auto_1rem] items-center gap-x-3 rounded-md px-2 py-2 text-sm transition-colors [grid-template-areas:'mark_name_action_more'_'._versions_versions_.'] @2xl:grid-cols-[1.75rem_minmax(0,14rem)_minmax(0,18rem)_minmax(10rem,1fr)_1rem] @2xl:[grid-template-areas:'mark_name_versions_action_more']",
          isCursor || isOpen ? "bg-accent" : "hover:bg-muted",
          isCursor && "ring-1 ring-ring/60 ring-inset"
        )}
      >
        {onToggle === null || mark === "off" ? (
          <span className="grid place-items-center [grid-area:mark]">
            <MarkIcon mark={mark} />
          </span>
        ) : (
          <span
            data-toggle
            className="-my-2 -ml-2 grid h-9 place-items-center self-start pl-2 [grid-area:mark]"
            onClick={(event) => {
              event.stopPropagation()
              onToggle(row.id)
            }}
          >
            <MarkIcon mark={mark} />
          </span>
        )}
        <span className="flex min-w-0 items-baseline gap-2 [grid-area:name]">
          <span
            className={cn(
              "truncate font-medium transition-colors",
              isQuiet && "text-muted-foreground"
            )}
          >
            {stepName(row.id)}
          </span>
          {row.isPrerelease && (
            <span className="text-xs text-warning">prerelease</span>
          )}
        </span>
        <Versions
          {...row}
          className={cn(
            "[grid-area:versions] empty:hidden",
            isQuiet && "opacity-70"
          )}
        />
        <span className="flex min-w-0 items-center gap-2 text-[0.8rem] [grid-area:action] @max-2xl:max-w-60">
          <span
            className={cn("size-1.5 shrink-0 rounded-full", TONE_DOT[tone])}
          />
          <span
            title={row.action}
            className={cn(
              "truncate",
              tone === "ok" || mark === "running"
                ? "text-muted-foreground"
                : TONE_TEXT[tone]
            )}
          >
            {row.action}
          </span>
        </span>
        <ChevronRight
          className={cn(
            "size-4 text-muted-foreground opacity-0 transition-[opacity,rotate] [grid-area:more] group-hover:opacity-60",
            isOpen && "opacity-60"
          )}
        />
      </div>
      <Collapsible isHidden={!showsParts}>
        <div className="mr-6 ml-14 flex flex-col gap-2 pt-1 pb-3">
          {row.failures.length > 0 && (
            <ul className="flex flex-col gap-1 rounded-md bg-destructive/10 px-3 py-2 font-mono text-xs leading-5 select-text">
              {row.failures.map((failure, index) => (
                <li key={index} className="break-words whitespace-pre-wrap">
                  {failure}
                </li>
              ))}
            </ul>
          )}
          <RecordList records={row.records} />
        </div>
      </Collapsible>
    </Collapsible>
  )
})

export function rowElementId(step: string): string {
  return `step-${step}`
}

/** Folds its content away instead of dropping it, so that the rows around it glide. */
export function Collapsible({
  isHidden,
  children,
}: {
  isHidden: boolean
  children: React.ReactNode
}) {
  return (
    <div
      inert={isHidden}
      className={cn(
        "grid transition-[grid-template-rows,opacity] duration-300 ease-out",
        isHidden ? "grid-rows-[0fr] opacity-0" : "grid-rows-[1fr]"
      )}
    >
      <div className="min-h-0 overflow-hidden">{children}</div>
    </div>
  )
}
