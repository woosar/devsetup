import * as React from "react"
import { Check } from "lucide-react"

import { STAGES, type Stage } from "@/lib/overview"
import { cn } from "@/lib/utils"

/** Where the setup stands. The highlight slides on to the next stage. */
export function Stepper({ stage }: { stage: Stage }) {
  const list = React.useRef<HTMLOListElement>(null)
  const [highlight, setHighlight] = React.useState({ left: 0, width: 0 })
  const current = STAGES.indexOf(stage)

  React.useLayoutEffect(() => {
    const measure = () => {
      const item = list.current?.children[current]
      if (item instanceof HTMLElement) {
        setHighlight({ left: item.offsetLeft, width: item.offsetWidth })
      }
    }
    measure()
    // The font may arrive after the first measurement and change the widths.
    const observer = new ResizeObserver(measure)
    if (list.current) {
      observer.observe(list.current)
    }
    return () => observer.disconnect()
  }, [current])

  return (
    <div className="relative">
      <span
        aria-hidden="true"
        className="absolute inset-y-0 rounded-full bg-secondary transition-[left,width] duration-300 ease-out"
        style={highlight}
      />
      <ol ref={list} aria-label="Setup" className="relative flex text-xs">
        {STAGES.map((name, index) => (
          <li
            key={name}
            aria-current={index === current ? "step" : undefined}
            className={cn(
              "flex h-7 items-center gap-1 px-3 font-medium transition-colors duration-300",
              index === current
                ? "text-secondary-foreground"
                : "text-muted-foreground"
            )}
          >
            {index < current && (
              <Check aria-label="done" className="size-3 opacity-70" />
            )}
            {name}
          </li>
        ))}
      </ol>
    </div>
  )
}
