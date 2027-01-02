import * as React from "react"

import { TerminalThemes } from "@/components/terminal-themes"
import { Input } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import { changeOption } from "@/lib/invocations"
import { optionText } from "@/lib/options"
import type { OptionValue, RunOption } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"

/** An option with the control that fits its kind. */
export function OptionField({ option }: { option: RunOption }) {
  const { value } = option
  switch (value.kind) {
    case "flag":
      return <FlagField option={option} isOn={value.on} />
    case "text":
      // A new value from outside replaces what stands in the field.
      return <TextField key={value.now} option={option} value={value} />
    case "choice":
      return (
        <TerminalThemes
          value={value.now}
          onChange={(choice) =>
            reportErrors(changeOption(option.id, { kind: "choose", choice }))
          }
        />
      )
  }
}

function FlagField({ option, isOn }: { option: RunOption; isOn: boolean }) {
  const id = React.useId()
  const text = optionText(option)
  return (
    <div className="flex items-start justify-between gap-6">
      <label htmlFor={id} className="min-w-0 text-sm">
        <span className="font-medium">{text.title}</span>
        <span className="mt-0.5 block text-[0.8rem] text-muted-foreground">
          {text.hint}
        </span>
      </label>
      <Switch
        id={id}
        checked={isOn}
        onCheckedChange={() =>
          reportErrors(changeOption(option.id, { kind: "flip" }))
        }
        className="mt-0.5"
      />
    </div>
  )
}

function TextField({
  option,
  value,
}: {
  option: RunOption
  value: Extract<OptionValue, { kind: "text" }>
}) {
  const id = React.useId()
  const text = optionText(option)
  const [draft, setDraft] = React.useState(value.now)
  const [problem, setProblem] = React.useState<string | null>(null)

  const save = () => {
    if (draft.trim() === value.now) {
      setProblem(null)
      return
    }
    changeOption(option.id, { kind: "text", text: draft }).then(
      () => setProblem(null),
      (reason: unknown) => setProblem(String(reason))
    )
  }

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Enter") {
      save()
    } else if (event.key === "Escape") {
      // Only takes the text back; another Escape closes the panel.
      event.stopPropagation()
      setDraft(value.now)
      setProblem(null)
      event.currentTarget.closest<HTMLElement>("input")?.blur()
    }
  }

  return (
    <div className="flex flex-col gap-1.5 text-sm">
      <label htmlFor={id} className="font-medium">
        {text.title}
      </label>
      <Input
        id={id}
        value={draft}
        placeholder={text.placeholder ?? value.default}
        spellCheck={false}
        aria-invalid={problem !== null}
        aria-describedby={`${id}-hint`}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={save}
        onKeyDown={handleKeyDown}
        className="font-mono text-[0.8rem]"
      />
      <p
        id={`${id}-hint`}
        className={
          problem === null
            ? "text-[0.8rem] text-muted-foreground"
            : "text-[0.8rem] text-destructive"
        }
      >
        {problem ?? text.hint}
      </p>
    </div>
  )
}
