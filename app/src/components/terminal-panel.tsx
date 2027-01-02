import { Plus, X } from "lucide-react"

import { TerminalScreen } from "@/components/terminal-screen"
import { Button } from "@/components/ui/button"
import type { TerminalInfo } from "@/lib/protocol"
import { cn } from "@/lib/utils"

interface TerminalPanelProps {
  terminal: TerminalInfo
  onNewShell: () => void
  onClose: () => void
}

/** The terminal at the bottom of the window. It stays after its program ended. */
export function TerminalPanel({
  terminal,
  onNewShell,
  onClose,
}: TerminalPanelProps) {
  const { id, title, state } = terminal
  const isRunning = state.name === "running"
  return (
    <section
      aria-label="Terminal"
      className="flex h-[40%] shrink-0 flex-col border-t bg-background"
    >
      <header className="flex h-10 shrink-0 items-center gap-3 border-b bg-sidebar pr-2 pl-6">
        <span
          aria-hidden="true"
          className={cn(
            "size-2 shrink-0 rounded-full",
            isRunning
              ? "bg-positive"
              : state.code === 0
                ? "bg-muted-foreground"
                : "bg-destructive"
          )}
        />
        <h2 title={title} className="min-w-0 truncate font-mono text-xs">
          {title}
        </h2>
        <span className="flex-1 text-xs whitespace-nowrap text-muted-foreground">
          {isRunning ? "Running" : `Ended with exit code ${state.code}`}
        </span>
        <Button variant="ghost" size="sm" onClick={onNewShell}>
          <Plus />
          New shell
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Close the terminal"
          onClick={onClose}
        >
          <X />
        </Button>
      </header>
      <TerminalScreen key={id} isRunning={isRunning} />
    </section>
  )
}
