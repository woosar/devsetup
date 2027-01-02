import * as React from "react"

/** Counts on from `elapsedMs`, which is only sent when something else changes. */
export function useElapsed(elapsedMs: number): number {
  const [extra, setExtra] = React.useState({ since: elapsedMs, ms: 0 })

  React.useEffect(() => {
    const start = performance.now()
    const timer = setInterval(
      () => setExtra({ since: elapsedMs, ms: performance.now() - start }),
      250
    )
    return () => clearInterval(timer)
  }, [elapsedMs])

  return elapsedMs + (extra.since === elapsedMs ? extra.ms : 0)
}
