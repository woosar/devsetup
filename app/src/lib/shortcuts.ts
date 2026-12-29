/** The keys, as the shortcut sheet lists them. What they do is in hooks/use-shortcuts.ts. */
export interface ShortcutGroup {
  title: string
  shortcuts: readonly { keys: readonly string[]; label: string }[]
}

export const SHORTCUTS: readonly ShortcutGroup[] = [
  {
    title: "Plan",
    shortcuts: [
      { keys: ["↑", "↓"], label: "Move" },
      { keys: ["Space"], label: "Select or leave out" },
      { keys: ["A"], label: "Select all or none" },
      { keys: ["→"], label: "Details" },
      { keys: ["←", "Esc"], label: "Close details" },
      { keys: ["P"], label: "Stable or prerelease" },
      { keys: ["Tab"], label: "Run settings" },
      { keys: ["D"], label: "Dry run on or off" },
      { keys: ["R"], label: "Check" },
      { keys: ["Enter"], label: "Run" },
    ],
  },
  {
    title: "During a run",
    shortcuts: [
      { keys: ["↑", "↓"], label: "Scroll the log" },
      { keys: ["PgUp", "PgDn"], label: "Scroll by a page" },
      { keys: ["F"], label: "Follow the newest line" },
      { keys: ["Tab"], label: "This step or all steps" },
      { keys: ["C"], label: "Stop after this step" },
    ],
  },
  {
    title: "Results",
    shortcuts: [
      { keys: ["↑", "↓"], label: "Move" },
      { keys: ["→"], label: "Details" },
      { keys: ["F"], label: "Next filter" },
      { keys: ["R"], label: "Run the failed steps again" },
      { keys: ["B"], label: "Back to the plan" },
    ],
  },
  {
    title: "Everywhere",
    shortcuts: [
      { keys: ["?"], label: "This list" },
      { keys: ["Q"], label: "Quit, except during a run" },
    ],
  },
]
