import * as React from "react"

import { closeTerminal, openTerminal } from "@/lib/invocations"
import type { IfBusy, TerminalJob } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"

/** What can be done with the terminal: run the plan or a shell in it, or close it. */
export type TerminalRequest = TerminalJob | "close"

interface TerminalActions {
  request: (request: TerminalRequest) => void
  /** Something still runs in the terminal, so the user has to confirm the request. */
  isAsking: boolean
  confirm: () => void
  dismiss: () => void
}

export function useTerminal(): TerminalActions {
  const [waiting, setWaiting] = React.useState<TerminalRequest | null>(null)

  const carryOut = (request: TerminalRequest, ifBusy: IfBusy) =>
    reportErrors(
      (request === "close"
        ? closeTerminal(ifBusy)
        : openTerminal(request, ifBusy)
      ).then((answer) => setWaiting(answer === "busy" ? request : null))
    )

  return {
    request: (request) => carryOut(request, "ask"),
    isAsking: waiting !== null,
    confirm: () => {
      if (waiting !== null) {
        setWaiting(null)
        carryOut(waiting, "end")
      }
    },
    dismiss: () => setWaiting(null),
  }
}
