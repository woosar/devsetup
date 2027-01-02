import { Keyboard, SlidersHorizontal, SquareTerminal } from "lucide-react"

import { Stepper } from "@/components/stepper"
import { ThemePicker } from "@/components/theme-picker"
import { Button } from "@/components/ui/button"
import type { Stage } from "@/lib/overview"
import { cn } from "@/lib/utils"

interface AppHeaderProps {
  platform: string | null
  stage: Stage | null
  /** How many options of the whole run differ from their default. */
  changedSettings: number
  isSettingsOpen: boolean
  /** null while there is nothing to set. */
  onToggleSettings: (() => void) | null
  /** null where devsetup doesn't work. */
  onNewShell: (() => void) | null
  onShowShortcuts: () => void
}

export function AppHeader({
  platform,
  stage,
  changedSettings,
  isSettingsOpen,
  onToggleSettings,
  onNewShell,
  onShowShortcuts,
}: AppHeaderProps) {
  return (
    <header className="grid h-13 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-4 border-b bg-sidebar px-4">
      <div className="flex min-w-0 items-center gap-2.5">
        <img src="/icon.svg" alt="" className="size-6" />
        <span className="text-sm font-semibold">devsetup</span>
        <span className="truncate text-xs text-muted-foreground max-md:hidden">
          {platform}
        </span>
      </div>
      {stage === null ? <span /> : <Stepper stage={stage} />}
      <div className="flex items-center justify-end gap-1">
        {onToggleSettings !== null && (
          <Button
            variant="ghost"
            aria-pressed={isSettingsOpen}
            onClick={onToggleSettings}
            className={cn(isSettingsOpen && "bg-muted")}
          >
            <SlidersHorizontal />
            <span className="max-lg:sr-only">Run settings</span>
            {changedSettings > 0 && (
              <span
                aria-label={`${changedSettings} changed`}
                className="flex h-4 min-w-4 items-center justify-center rounded-full bg-secondary px-1 text-[0.65rem] font-semibold text-secondary-foreground"
              >
                {changedSettings}
              </span>
            )}
          </Button>
        )}
        {onNewShell !== null && (
          <Button variant="ghost" onClick={onNewShell}>
            <SquareTerminal />
            <span className="max-lg:sr-only">New shell</span>
          </Button>
        )}
        <ThemePicker />
        <Button
          variant="ghost"
          size="icon"
          aria-label="Keyboard shortcuts"
          onClick={onShowShortcuts}
        >
          <Keyboard />
        </Button>
      </div>
    </header>
  )
}
