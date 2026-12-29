import { Versions } from "@/components/versions"
import type { ToolRecord } from "@/lib/protocol"
import { TONE_TEXT } from "@/lib/tones"
import { cn } from "@/lib/utils"

/** The outcome of each tool of a step. */
export function RecordList({
  records,
  className,
}: {
  records: readonly ToolRecord[]
  className?: string
}) {
  return (
    <ul className={cn("flex flex-col gap-2.5 text-[0.8rem]", className)}>
      {records.map((record, index) => (
        <li
          key={index}
          className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-0.5"
        >
          <span className="truncate font-medium">{record.tool}</span>
          <span className={TONE_TEXT[record.tone]}>{record.action}</span>
          <Versions {...record} className="col-span-2 empty:hidden" />
          {record.note !== "" && (
            <span className="col-span-2 break-words whitespace-pre-line text-muted-foreground select-text">
              {record.note}
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}
