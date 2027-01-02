import {
  Check,
  Monitor,
  Moon,
  Palette as PaletteIcon,
  Sun,
  type LucideIcon,
} from "lucide-react"

import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/segmented"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover"
import { useTheme } from "@/components/theme-provider"
import {
  PALETTES,
  PALETTE_NAMES,
  PALETTE_PREVIEWS,
  type Palette,
} from "@/lib/themes"
import { cn } from "@/lib/utils"

type Mode = "light" | "dark" | "system"

const MODES: { value: Mode; label: string; Icon: LucideIcon }[] = [
  { value: "light", label: "Light", Icon: Sun },
  { value: "dark", label: "Dark", Icon: Moon },
  { value: "system", label: "System", Icon: Monitor },
]

/** Two rows of the app in the colours of the theme. */
function PalettePreview({
  palette,
  mode,
}: {
  palette: Palette
  mode: "light" | "dark"
}) {
  const colors = PALETTE_PREVIEWS[palette][mode]
  const bar = (color: string, width: string) => (
    <span
      className="h-1 rounded-full"
      style={{ background: color, width, opacity: 0.9 }}
    />
  )
  return (
    <span
      aria-hidden="true"
      className="flex h-14 flex-col justify-center gap-2 rounded-md border px-2.5"
      style={{ background: colors.page, borderColor: colors.border }}
    >
      <span className="flex items-center gap-1.5">
        <span
          className="size-2 rounded-[2px]"
          style={{ background: colors.accent }}
        />
        {bar(colors.swatches[1], "42%")}
        {bar(colors.muted, "22%")}
      </span>
      <span className="flex items-center gap-1.5">
        <span
          className="size-2 rounded-[2px]"
          style={{ background: colors.accent }}
        />
        {bar(colors.swatches[1], "28%")}
        {bar(colors.danger, "18%")}
      </span>
    </span>
  )
}

/** The look of the app itself. The theme of the terminals is an option of its step. */
export function ThemePicker() {
  const { theme, setTheme, resolvedTheme, palette, setPalette } = useTheme()

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="icon" aria-label="App theme">
          <PaletteIcon />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        sideOffset={8}
        aria-label="App theme"
        className="flex w-[27rem] flex-col gap-3 rounded-lg p-3"
      >
        <div className="grid grid-cols-3 gap-2">
          {PALETTES.map((option) => {
            const isActive = option === palette
            return (
              <button
                key={option}
                type="button"
                aria-pressed={isActive}
                onClick={() => setPalette(option)}
                className={cn(
                  "flex flex-col gap-1.5 rounded-lg border p-1.5 text-left transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
                  isActive
                    ? "border-primary"
                    : "border-transparent hover:border-input"
                )}
              >
                <PalettePreview palette={option} mode={resolvedTheme} />
                <span className="flex h-5 items-center justify-between px-1 text-xs font-medium">
                  {PALETTE_NAMES[option]}
                  {isActive && <Check className="size-3.5 text-primary" />}
                </span>
              </button>
            )
          })}
        </div>
        <Segmented
          label="Light or dark"
          value={theme}
          options={MODES}
          onChange={setTheme}
        />
      </PopoverContent>
    </Popover>
  )
}
