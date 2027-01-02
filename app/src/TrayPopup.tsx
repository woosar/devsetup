import * as React from "react"

import { Button } from "@/components/ui/button"
import { formatCheckedAt } from "@/lib/format"
import { connectPopup, openWindow, updateTools } from "@/lib/invocations"
import type { Overview, ToolStatus } from "@/lib/protocol"
import { cn } from "@/lib/utils"

/** What a click on the tray icon opens: every tool, with the updates on top. */
export function TrayPopup() {
  const [overview, setOverview] = React.useState<Overview | null>(null)
  React.useEffect(() => {
    // The popup has no place for an error, and the menu of the icon still works.
    connectPopup(setOverview).catch(() => undefined)
  }, [])

  if (overview === null) {
    return null
  }
  const { activity, tools, updates } = overview
  return (
    <div className="flex h-screen flex-col border">
      <header className="border-b px-4 py-3">
        <h1 className="text-sm font-semibold">devsetup</h1>
        <p className="text-[0.8rem] text-muted-foreground">
          {statusText(overview)}
        </p>
      </header>
      <ul className="min-h-0 flex-1 scroll-quiet overflow-y-auto py-1">
        {tools.map((tool, index) => (
          // A step can report two tools of the same name.
          <ToolRow key={`${tool.step} ${index}`} tool={tool} />
        ))}
      </ul>
      <footer className="flex gap-2 border-t px-4 py-3">
        <Button
          className="flex-1"
          disabled={updates === 0 || activity !== "idle"}
          onClick={() => void updateTools()}
        >
          {updateText(overview)}
        </Button>
        <Button
          variant="outline"
          className="flex-1"
          onClick={() => void openWindow()}
        >
          Open devsetup
        </Button>
      </footer>
    </div>
  )
}

function ToolRow({ tool }: { tool: ToolStatus }) {
  const isOutdated = tool.standing === "outdated"
  return (
    <li className="flex items-baseline gap-3 px-4 py-1 text-[0.8rem]">
      <span className={cn("flex-1 truncate", isOutdated && "font-medium")}>
        {tool.tool}
      </span>
      <span
        className={cn(
          "shrink-0 font-mono text-xs",
          isOutdated ? "text-warning" : "text-muted-foreground"
        )}
      >
        {versionText(tool)}
      </span>
    </li>
  )
}

function updateText({ updates, tools }: Overview): string {
  if (updates > 0) {
    return `Update (${updates})`
  }
  return tools.some(({ standing }) => standing === "outdated")
    ? "None selected"
    : "No updates"
}

function versionText({ standing, installed, latest }: ToolStatus): string {
  switch (standing) {
    case "outdated":
      return [installed, latest || "update"].filter(Boolean).join(" → ")
    case "missing":
      return "not installed"
    case "current":
    case "unclear":
      return installed
  }
}

function statusText({ activity, checkedAt }: Overview): string {
  switch (activity) {
    case "checking":
      return "Checking…"
    case "running":
      return "A run is in progress"
    case "idle":
      return checkedAt === null
        ? "Not checked yet"
        : `Last check: ${formatCheckedAt(checkedAt)}`
  }
}
