import * as React from "react"

import { PanelSection } from "@/components/side-panel"
import { Segmented } from "@/components/segmented"
import { Switch } from "@/components/ui/switch"
import { appSettings, setAutostart, setCheckInterval } from "@/lib/invocations"
import type { AppSettings, CheckInterval } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"

const INTERVALS: readonly { value: CheckInterval; label: string }[] = [
  { value: "6h", label: "6 h" },
  { value: "12h", label: "12 h" },
  { value: "daily", label: "Daily" },
  { value: "weekly", label: "Weekly" },
  { value: "off", label: "Off" },
]

/** The settings of the app itself. They don't change what a run does. */
export function AppSettingsSection() {
  const switchId = React.useId()
  const [settings, setSettings] = React.useState<AppSettings | null>(null)
  const load = React.useCallback(
    () => reportErrors(appSettings().then(setSettings)),
    []
  )
  React.useEffect(load, [load])

  if (settings === null) {
    return null
  }

  /** Shows `next` at once, and what really holds if Rust refuses it. */
  const save = (next: AppSettings, request: Promise<void>) => {
    setSettings(next)
    request.catch(load)
    reportErrors(request)
  }

  return (
    <PanelSection title="App">
      <div className="flex flex-col gap-1.5 text-sm">
        <span className="font-medium">Check for updates</span>
        <Segmented
          label="Check for updates"
          value={settings.checkInterval}
          options={INTERVALS}
          onChange={(checkInterval) =>
            save(
              { ...settings, checkInterval },
              setCheckInterval(checkInterval)
            )
          }
        />
        <p className="text-[0.8rem] text-muted-foreground">
          Runs in the background and tells you about new updates of the selected
          steps.
        </p>
      </div>
      <div className="flex items-start justify-between gap-6">
        <label htmlFor={switchId} className="min-w-0 text-sm">
          <span className="font-medium">Start at sign-in</span>
          <span className="mt-0.5 block text-[0.8rem] text-muted-foreground">
            devsetup starts hidden in the tray.
          </span>
        </label>
        <Switch
          id={switchId}
          checked={settings.autostart === "on"}
          onCheckedChange={(isOn) => {
            const autostart = isOn ? "on" : "off"
            save({ ...settings, autostart }, setAutostart(autostart))
          }}
          className="mt-0.5"
        />
      </div>
    </PanelSection>
  )
}
