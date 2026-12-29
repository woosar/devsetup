import { ArrowRight } from "lucide-react"

import type { Tone } from "@/lib/protocol"
import { TONE_TEXT } from "@/lib/tones"
import { cn } from "@/lib/utils"

interface VersionsProps {
  installed: string
  latest: string
  tone: Tone
  className?: string
}

/** The installed version, and the one it would become or became if that differs. */
export function Versions({
  installed,
  latest,
  tone,
  className,
}: VersionsProps) {
  const isNew = latest !== "" && latest !== installed
  return (
    <span
      className={cn(
        "flex min-w-0 items-center gap-1.5 font-mono text-xs text-muted-foreground",
        className
      )}
    >
      {installed !== "" && <span className="truncate">{installed}</span>}
      {isNew && (
        <>
          {installed !== "" && (
            <ArrowRight
              aria-label="to"
              className="size-3 shrink-0 opacity-60"
            />
          )}
          <span className={cn("truncate", TONE_TEXT[tone])}>{latest}</span>
        </>
      )}
    </span>
  )
}
