import * as React from "react"

import { connect } from "@/lib/invocations"
import { reportErrors, reportRefusal } from "@/lib/report-errors"
import {
  INITIAL_STATE,
  screenReducer,
  type ScreenAction,
  type ScreenState,
} from "@/lib/screen-state"

/** What Rust has told the window, kept current while the app is open. */
export function useScreenState(): [ScreenState, React.Dispatch<ScreenAction>] {
  const [state, dispatch] = React.useReducer(screenReducer, INITIAL_STATE)

  React.useEffect(() => {
    // Development mounts twice; only the last connection counts.
    let isCurrent = true
    reportErrors(
      connect((update) => {
        if (!isCurrent) {
          return
        }
        if (update.kind === "refused") {
          reportRefusal(update.reason)
        } else {
          dispatch(update)
        }
      })
    )
    return () => {
      isCurrent = false
    }
  }, [])

  return [state, dispatch]
}
