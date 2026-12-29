import * as React from "react"
import { ArrowDown } from "lucide-react"

import { Segmented } from "@/components/segmented"
import { Transcript } from "@/components/transcript"
import { Button } from "@/components/ui/button"
import type { RunStep } from "@/lib/protocol"
import type { Transcripts } from "@/lib/screen-state"
import { stepName } from "@/lib/steps"

export type LogRange = "step" | "all"

/** What the keys can do with the log. */
export interface LogControls {
  scrollBy: (amount: "line" | "page", direction: 1 | -1) => void
  toggleFollowing: () => void
}

interface LogPanelProps {
  steps: readonly RunStep[]
  /** The step whose log is shown when the range is one step. */
  step: string | null
  range: LogRange
  onRange: (range: LogRange) => void
  transcripts: Transcripts
  ref: React.Ref<LogControls>
}

const LINE = 20
/** How far from the end still counts as the end. */
const SLACK = 4

/** The output of a run while it happens. It follows the newest line until you scroll up. */
export function LogPanel({
  steps,
  step,
  range,
  onRange,
  transcripts,
  ref,
}: LogPanelProps) {
  const [isFollowing, setIsFollowing] = React.useState(true)
  const view = React.useRef<HTMLDivElement>(null)

  React.useLayoutEffect(() => {
    if (isFollowing && view.current) {
      view.current.scrollTop = view.current.scrollHeight
    }
  }, [isFollowing, transcripts, range, step])

  React.useImperativeHandle(
    ref,
    () => ({
      scrollBy: (amount, direction) => {
        const element = view.current
        if (element) {
          const distance =
            amount === "line" ? LINE : element.clientHeight - 2 * LINE
          setIsFollowing(false)
          element.scrollBy({ top: direction * distance })
        }
      },
      toggleFollowing: () => setIsFollowing((following) => !following),
    }),
    []
  )

  const handleScroll = () => {
    const element = view.current
    if (element) {
      const rest =
        element.scrollHeight - element.scrollTop - element.clientHeight
      if (rest < SLACK) {
        setIsFollowing(true)
      }
    }
  }

  // Only the user turns these; new lines move the view without them.
  const handleWheel = (event: React.WheelEvent) => {
    if (event.deltaY < 0) {
      setIsFollowing(false)
    }
  }

  const reported = steps.filter(({ state }) => state !== "queued")
  return (
    <div className="relative flex h-full flex-col">
      <div className="flex h-11 shrink-0 items-center justify-between gap-3 border-b px-4">
        <h2 className="truncate text-[0.8rem] font-medium">
          {range === "all" || step === null ? "Log" : `Log · ${stepName(step)}`}
        </h2>
        <Segmented
          label="Lines to show"
          value={range}
          options={[
            { value: "step", label: "This step" },
            { value: "all", label: "All steps" },
          ]}
          onChange={onRange}
        />
      </div>
      <div
        ref={view}
        tabIndex={-1}
        onScroll={handleScroll}
        onWheel={handleWheel}
        onPointerDown={() => setIsFollowing(false)}
        className="min-h-0 flex-1 scroll-quiet overflow-y-auto px-4 py-3 outline-none"
      >
        {range === "step" ? (
          <Transcript pieces={step === null ? [] : (transcripts[step] ?? [])} />
        ) : (
          reported.map(({ id }) => (
            <section key={id} className="mb-4">
              <h3 className="mb-1 text-xs font-semibold text-primary">
                {stepName(id)}
              </h3>
              <Transcript pieces={transcripts[id] ?? []} />
            </section>
          ))
        )}
      </div>
      {!isFollowing && (
        <Button
          size="sm"
          variant="outline"
          onClick={() => setIsFollowing(true)}
          className="absolute right-4 bottom-4 animate-in bg-popover! duration-200 fade-in-0 slide-in-from-bottom-2"
        >
          <ArrowDown />
          Follow
        </Button>
      )}
    </div>
  )
}
