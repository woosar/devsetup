import * as React from "react"
import { Check, Copy, FileText } from "lucide-react"

import { Button } from "@/components/ui/button"
import { commandLine } from "@/lib/format"
import { openLog } from "@/lib/invocations"
import { reportErrors } from "@/lib/report-errors"

/** The same run as a command, to use in a terminal or a script. */
export function CommandBar({ args }: { args: readonly string[] }) {
  const command = commandLine(args)
  // Which command was copied, so that a changed one can be copied again.
  const [copied, setCopied] = React.useState<string | null>(null)
  const isCopied = copied === command

  const copy = () => {
    reportErrors(
      navigator.clipboard.writeText(command).then(() => setCopied(command))
    )
  }

  return (
    <Bar label="Same run in a terminal">
      <code className="min-w-0 flex-1 truncate font-mono text-xs select-text">
        {command}
      </code>
      <Button variant="ghost" size="sm" onClick={copy}>
        {isCopied ? <Check className="text-positive" /> : <Copy />}
        {isCopied ? "Copied" : "Copy"}
      </Button>
    </Bar>
  )
}

/** Where the transcript of the run is. */
export function LogBar({ log }: { log: string }) {
  return (
    <Bar label="Log">
      <code
        title={log}
        className="min-w-0 flex-1 truncate font-mono text-xs select-text"
      >
        {log}
      </code>
      <Button variant="ghost" size="sm" onClick={() => reportErrors(openLog())}>
        <FileText />
        Open log
      </Button>
    </Bar>
  )
}

function Bar({
  label,
  children,
}: {
  label: string
  children: React.ReactNode
}) {
  return (
    <footer className="flex h-10 shrink-0 items-center gap-3 border-t bg-sidebar pr-2 pl-6">
      <span className="text-xs whitespace-nowrap text-muted-foreground">
        {label}
      </span>
      {children}
    </footer>
  )
}
