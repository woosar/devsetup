import { AppSettingsSection } from "@/components/app-settings-section"
import { OptionField } from "@/components/option-field"
import { PanelContent, PanelSection } from "@/components/side-panel"
import type { RunOption } from "@/lib/protocol"

/** The options of the whole run. Those of one tool are in the details of its step. */
export function RunSettings({
  options,
  onClose,
}: {
  options: readonly RunOption[]
  onClose: () => void
}) {
  return (
    <PanelContent
      title="Run settings"
      subtitle="They apply to every step."
      onClose={onClose}
    >
      <PanelSection>
        {options.map((option) => (
          <OptionField key={option.id} option={option} />
        ))}
      </PanelSection>
      <AppSettingsSection />
    </PanelContent>
  )
}
