import * as React from "react"

import { AppHeader } from "@/components/app-header"
import { Unsupported } from "@/components/notices"
import { CloseDialog } from "@/components/run-dialogs"
import { EndTerminalDialog } from "@/components/end-terminal-dialog"
import { ShortcutSheet } from "@/components/shortcut-sheet"
import { TerminalPanel } from "@/components/terminal-panel"
import { Toaster } from "@/components/ui/sonner"
import { WorkspaceView } from "@/components/workspace-view"
import { useScreenState } from "@/hooks/use-screen-state"
import { useShortcuts } from "@/hooks/use-shortcuts"
import { useTerminal } from "@/hooks/use-terminal"
import type { Interrupted } from "@/lib/protocol"
import type { ScreenState } from "@/lib/screen-state"

export function App() {
  const [state, dispatch] = useScreenState()
  const { workspace, transcripts, terminal, isPasswordNeeded } = state
  const terminalActions = useTerminal()
  const [isSheetOpen, setIsSheetOpen] = React.useState(false)
  const showShortcuts = () => setIsSheetOpen(true)
  useShortcuts({ "?": showShortcuts })

  return (
    <div className="flex h-screen flex-col">
      {workspace === null || workspace.unsupported !== null ? (
        <>
          <AppHeader
            platform={null}
            stage={null}
            changedSettings={0}
            isSettingsOpen={false}
            onToggleSettings={null}
            onNewShell={null}
            onShowShortcuts={showShortcuts}
          />
          {workspace !== null && workspace.unsupported !== null && (
            <Unsupported reason={workspace.unsupported} />
          )}
        </>
      ) : (
        <WorkspaceView
          workspace={workspace}
          transcripts={transcripts}
          isPasswordNeeded={isPasswordNeeded}
          onPasswordNeeded={() => dispatch({ kind: "passwordNeeded" })}
          onPasswordAnswered={() => dispatch({ kind: "passwordAnswered" })}
          onNewShell={() => terminalActions.request("shell")}
          onRunInTerminal={() => terminalActions.request("run")}
          onShowShortcuts={showShortcuts}
        />
      )}
      {terminal !== null && (
        <TerminalPanel
          terminal={terminal}
          onNewShell={() => terminalActions.request("shell")}
          onClose={() => terminalActions.request("close")}
        />
      )}
      <ShortcutSheet isOpen={isSheetOpen} onOpenChange={setIsSheetOpen} />
      <CloseDialog
        interrupts={stillInterrupted(state)}
        onAnswer={() => dispatch({ kind: "closeAnswered" })}
      />
      <EndTerminalDialog
        isOpen={terminalActions.isAsking && terminal?.state.name === "running"}
        onEnd={terminalActions.confirm}
        onKeep={terminalActions.dismiss}
      />
      <Toaster position="bottom-center" />
    </div>
  )
}

/** What quitting would end, unless it is over by now. */
function stillInterrupted({
  closeInterrupts,
  workspace,
  terminal,
}: ScreenState): Interrupted | null {
  const isOver =
    closeInterrupts === "run"
      ? workspace?.phase.name !== "running"
      : terminal?.state.name !== "running"
  return isOver ? null : closeInterrupts
}
