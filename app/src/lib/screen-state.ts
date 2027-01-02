import type {
  Interrupted,
  Line,
  Source,
  TerminalInfo,
  Update,
  Workspace,
} from "@/lib/protocol"

/** The lines of each step, in the pieces they arrived in, so that old ones aren't drawn again. */
export type Transcripts = Readonly<Record<string, readonly (readonly Line[])[]>>

/** What Rust has told the window so far. */
export interface ScreenState {
  /** null until the first update. */
  workspace: Workspace | null
  transcripts: Readonly<Record<Source, Transcripts>>
  /** null while it is closed. */
  terminal: TerminalInfo | null
  /** What quitting would end, while the user has to confirm it. */
  closeInterrupts: Interrupted | null
  /** A run waits for the password for sudo. */
  isPasswordNeeded: boolean
}

export const INITIAL_STATE: ScreenState = {
  workspace: null,
  transcripts: { check: {}, run: {} },
  terminal: null,
  closeInterrupts: null,
  isPasswordNeeded: false,
}

/** A refusal is shown once and leaves nothing behind, so it isn't part of the state. */
export type ScreenAction =
  | Exclude<Update, { kind: "refused" }>
  | { kind: "closeAnswered" }
  | { kind: "passwordAnswered" }

export function screenReducer(
  state: ScreenState,
  action: ScreenAction
): ScreenState {
  switch (action.kind) {
    case "workspace":
      return { ...state, workspace: action.workspace }
    case "terminal":
      return { ...state, terminal: action.terminal }
    case "linesCleared":
      return {
        ...state,
        transcripts: { ...state.transcripts, [action.source]: {} },
      }
    case "lines": {
      const transcripts = state.transcripts[action.source]
      const pieces = transcripts[action.step] ?? []
      return {
        ...state,
        transcripts: {
          ...state.transcripts,
          [action.source]: {
            ...transcripts,
            [action.step]: [...pieces, action.lines],
          },
        },
      }
    }
    case "closeRequested":
      return { ...state, closeInterrupts: action.interrupts }
    case "closeAnswered":
      return { ...state, closeInterrupts: null }
    case "passwordNeeded":
      return { ...state, isPasswordNeeded: true }
    case "passwordAnswered":
      return { ...state, isPasswordNeeded: false }
  }
}
