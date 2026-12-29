import * as React from "react"
import { Check } from "lucide-react"
import { RadioGroup } from "radix-ui"

import { terminalThemes } from "@/lib/invocations"
import type { TerminalTheme } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"

const RED = 1
const GREEN = 2
const YELLOW = 3
const BLUE = 4
const CYAN = 6

interface TerminalThemesProps {
  value: string
  onChange: (slug: string) => void
}

/** The themes for the terminals, each as a small terminal in its own colours. */
export function TerminalThemes({ value, onChange }: TerminalThemesProps) {
  const [themes, setThemes] = React.useState<readonly TerminalTheme[]>([])

  React.useEffect(() => {
    reportErrors(terminalThemes().then(setThemes))
  }, [])

  return (
    <RadioGroup.Root
      aria-label="Terminal theme"
      value={value}
      onValueChange={onChange}
      className="grid grid-cols-2 gap-3"
    >
      {themes.map((theme) => (
        <RadioGroup.Item
          key={theme.slug}
          value={theme.slug}
          className="group rounded-lg border p-1 text-left transition-colors outline-none hover:border-input focus-visible:ring-3 focus-visible:ring-ring/50 data-[state=checked]:border-primary"
        >
          <MiniTerminal theme={theme} />
          <span className="flex h-7 items-center justify-between px-2 text-xs font-medium">
            {theme.name}
            <Check className="size-3.5 text-primary opacity-0 group-data-[state=checked]:opacity-100" />
          </span>
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  )
}

function MiniTerminal({ theme }: { theme: TerminalTheme }) {
  const { ansi, background, foreground, cursor } = theme
  return (
    <span
      aria-hidden="true"
      className="flex flex-col gap-0.5 rounded-md px-2.5 py-2 font-mono text-[0.65rem] leading-4 whitespace-pre"
      style={{ background, color: foreground }}
    >
      <span>
        <span style={{ color: ansi[BLUE] }}>~/code</span>{" "}
        <span style={{ color: ansi[GREEN] }}>main</span>
      </span>
      <span>
        <span style={{ color: ansi[CYAN] }}>❯</span> git status
        <span
          className="ml-1 inline-block h-2.5 w-1.5 align-[-0.1rem]"
          style={{ background: cursor }}
        />
      </span>
      <span>
        <span style={{ color: ansi[YELLOW] }}>M</span> app.rs{" "}
        <span style={{ color: ansi[RED] }}>D</span> old.rs
      </span>
      <span className="mt-1 flex gap-1">
        {ansi.slice(1, 7).map((color, index) => (
          <span
            key={index}
            className="h-1.5 flex-1 rounded-full"
            style={{ background: color }}
          />
        ))}
      </span>
    </span>
  )
}
