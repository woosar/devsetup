import * as React from "react"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import type { Interrupted, Results } from "@/lib/protocol"
import {
  cancelRun,
  postponeRestart,
  quit,
  restartWindows,
} from "@/lib/invocations"
import { reportErrors } from "@/lib/report-errors"

/** WSL only works after Windows restarts. */
export function RestartDialog({
  results,
  onLater,
}: {
  /** null while no run has ended. */
  results: Results | null
  onLater: () => void
}) {
  const restart = results?.restart ?? "settled"
  const seconds = results?.restartDelaySeconds
  const isScheduled = restart === "scheduled"
  const postpone = () => {
    reportErrors(postponeRestart())
    onLater()
  }
  return (
    <AlertDialog open={restart !== "settled"}>
      <AlertDialogContent
        className="sm:max-w-md!"
        onEscapeKeyDown={(event) => {
          event.preventDefault()
          if (!isScheduled) {
            postpone()
          }
        }}
        onKeyDown={(event) => {
          if (event.key.toLowerCase() === "l" && !isScheduled) {
            postpone()
          }
        }}
      >
        <AlertDialogHeader>
          <AlertDialogTitle>
            {isScheduled
              ? `Windows restarts in ${seconds} seconds`
              : "Restart Windows to finish WSL"}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {isScheduled
              ? "devsetup opens again after you sign in. To stop the restart, run shutdown /a in a terminal."
              : "WSL is installed but only starts working after a restart. devsetup opens again after you sign in and checks that everything is in place. No distro is installed or started."}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {!isScheduled && (
          <AlertDialogFooter>
            <AlertDialogCancel
              onClick={(event) => {
                event.preventDefault()
                postpone()
              }}
            >
              Later
            </AlertDialogCancel>
            <AlertDialogAction
              autoFocus
              onClick={(event) => {
                // Stays open and says what happens now.
                event.preventDefault()
                reportErrors(restartWindows())
              }}
            >
              Restart now
            </AlertDialogAction>
          </AlertDialogFooter>
        )}
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** Quitting now would cut a run short, or what runs in the terminal. */
export function CloseDialog({
  interrupts,
  onAnswer,
}: {
  /** null while there is nothing to ask. */
  interrupts: Interrupted | null
  onAnswer: () => void
}) {
  // The dialog keeps its text while it fades out.
  const [shown, setShown] = React.useState<Interrupted>("run")
  if (interrupts !== null && interrupts !== shown) {
    setShown(interrupts)
  }
  const isRun = shown === "run"
  return (
    <AlertDialog
      open={interrupts !== null}
      onOpenChange={(open) => !open && onAnswer()}
    >
      <AlertDialogContent className="sm:max-w-lg!">
        <AlertDialogHeader>
          <AlertDialogTitle>
            {isRun ? "A run is in progress" : "The terminal is still in use"}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {isRun
              ? "Quitting now can leave the current step half installed. You can also stop after this step, which leaves everything in order."
              : "Quitting now ends what runs in it. A run of devsetup can leave its current step half installed."}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogAction
            variant="destructive"
            onClick={() => reportErrors(quit())}
          >
            Quit now
          </AlertDialogAction>
          {isRun && (
            <AlertDialogAction
              variant="outline"
              onClick={() => reportErrors(cancelRun())}
            >
              Stop after this step
            </AlertDialogAction>
          )}
          <AlertDialogCancel variant="default">Keep running</AlertDialogCancel>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
