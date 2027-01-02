import * as React from "react"

import { AppHeader } from "@/components/app-header"
import { Unsupported } from "@/components/notices"
import { CloseDialog } from "@/components/run-dialogs"
import { ShortcutSheet } from "@/components/shortcut-sheet"
import { Toaster } from "@/components/ui/sonner"
import { WorkspaceView } from "@/components/workspace-view"
import { useScreenState } from "@/hooks/use-screen-state"
import { useShortcuts } from "@/hooks/use-shortcuts"

export function App() {
  const [state, dispatch] = useScreenState()
  const { workspace, transcripts, isCloseRequested, isPasswordNeeded } = state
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
          onShowShortcuts={showShortcuts}
        />
      )}
      <ShortcutSheet isOpen={isSheetOpen} onOpenChange={setIsSheetOpen} />
      <CloseDialog
        isOpen={isCloseRequested && workspace?.phase.name === "running"}
        onAnswer={() => dispatch({ kind: "closeAnswered" })}
      />
      <Toaster position="bottom-center" />
    </div>
  )
}
