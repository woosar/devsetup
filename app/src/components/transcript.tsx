import * as React from "react"

import type { Line } from "@/lib/protocol"
import { TONE_TEXT } from "@/lib/tones"
import { cn } from "@/lib/utils"

/** The lines of a step as the console would print them. */
export function Transcript({
  pieces,
}: {
  pieces: readonly (readonly Line[])[]
}) {
  return (
    <div className="font-mono text-xs leading-5 select-text">
      {pieces.map((lines, index) => (
        <Piece key={index} lines={lines} />
      ))}
    </div>
  )
}

/** Lines that arrived together never change, so a long log only draws what is new. */
const Piece = React.memo(function Piece({ lines }: { lines: readonly Line[] }) {
  return (
    <div className="[contain-intrinsic-size:auto_1.25rem] [content-visibility:auto]">
      {lines.map((line, index) => (
        <p key={index} className="flex gap-2">
          {line.marker !== "" && (
            <span
              className={cn(
                "shrink-0 whitespace-pre",
                TONE_TEXT[line.markerTone]
              )}
            >
              {line.marker}
            </span>
          )}
          <span
            className={cn(
              "min-w-0 break-words whitespace-pre-wrap",
              TONE_TEXT[line.tone]
            )}
          >
            {line.text}
          </span>
        </p>
      ))}
    </div>
  )
})
