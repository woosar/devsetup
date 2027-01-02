import type { LucideIcon } from "lucide-react"
import { RadioGroup } from "radix-ui"

import { cn } from "@/lib/utils"

interface SegmentedProps<Value extends string> {
  /** For screen readers. */
  label: string
  value: Value
  options: readonly { value: Value; label: string; Icon?: LucideIcon }[]
  onChange: (value: Value) => void
  className?: string
}

/** One of a few, all visible, with a thumb that slides to the chosen one. */
export function Segmented<Value extends string>({
  label,
  value,
  options,
  onChange,
  className,
}: SegmentedProps<Value>) {
  const index = options.findIndex((option) => option.value === value)
  return (
    <RadioGroup.Root
      aria-label={label}
      value={value}
      onValueChange={(next) => onChange(next as Value)}
      orientation="horizontal"
      className={cn(
        "relative grid auto-cols-fr grid-flow-col rounded-lg bg-muted p-0.5",
        className
      )}
    >
      <span
        aria-hidden="true"
        className="absolute inset-y-0.5 left-0.5 rounded-md border border-input bg-popover transition-transform duration-200 ease-out"
        style={{
          width: `calc((100% - 0.25rem) / ${options.length})`,
          transform: `translateX(${index * 100}%)`,
        }}
      />
      {options.map((option) => (
        <RadioGroup.Item
          key={option.value}
          value={option.value}
          className="relative flex h-7 items-center justify-center gap-1.5 rounded-md px-2.5 text-xs font-medium whitespace-nowrap text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-[state=checked]:text-foreground [&_svg]:size-3.5"
        >
          {option.Icon && <option.Icon />}
          {option.label}
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  )
}
