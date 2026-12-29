import { OptionField } from "@/components/option-field"
import { RecordList } from "@/components/record-list"
import { Segmented } from "@/components/segmented"
import { PanelContent, PanelSection } from "@/components/side-panel"
import { Transcript } from "@/components/transcript"
import { switchTrack } from "@/lib/invocations"
import type { Line, RunOption, Step, ToolRecord } from "@/lib/protocol"
import { reportErrors } from "@/lib/report-errors"
import { stepName } from "@/lib/steps"

interface StepDetailsProps {
  step: Step
  records: readonly ToolRecord[]
  pieces: readonly (readonly Line[])[]
  /** The options of this step; empty where they can't be changed. */
  options: readonly RunOption[]
  /** Whether the results come from a run, not from a check. */
  isResult: boolean
  onClose: () => void
}

/** What a step found or did, and the choices that belong to it. */
export function StepDetails({
  step,
  records,
  pieces,
  options,
  isResult,
  onClose,
}: StepDetailsProps) {
  const showsTrack = !isResult && step.track !== null
  return (
    <PanelContent
      title={stepName(step.id)}
      subtitle={step.label}
      onClose={onClose}
    >
      {(records.length > 0 || pieces.length === 0) && (
        <PanelSection>
          {records.length > 0 ? (
            <RecordList records={records} />
          ) : (
            <p className="text-[0.8rem] text-muted-foreground">
              {isResult
                ? "This step did not report a result."
                : "No check result for this step yet."}
            </p>
          )}
        </PanelSection>
      )}
      {(showsTrack || options.length > 0) && (
        <PanelSection title="Options">
          {showsTrack && step.track !== null && (
            <div className="flex items-center justify-between gap-6 text-sm">
              <span className="font-medium">Releases</span>
              <Segmented
                label="Releases"
                value={step.track}
                options={[
                  { value: "stable", label: "Stable" },
                  { value: "prerelease", label: "Prerelease" },
                ]}
                onChange={() => reportErrors(switchTrack(step.id))}
                className="w-48"
              />
            </div>
          )}
          {options.map((option) => (
            <OptionField key={option.id} option={option} />
          ))}
        </PanelSection>
      )}
      {pieces.length > 0 && (
        <PanelSection
          title={isResult ? "What the run did" : "What the check found"}
        >
          <Transcript pieces={pieces} />
        </PanelSection>
      )}
    </PanelContent>
  )
}
