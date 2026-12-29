import type { Tone } from "@/lib/protocol"

/** The colour of a text with this meaning. */
export const TONE_TEXT: Record<Tone, string> = {
  plain: "text-foreground",
  ok: "text-positive",
  changed: "text-positive",
  update: "text-warning",
  install: "text-primary",
  fail: "text-destructive",
  dim: "text-muted-foreground",
  running: "text-primary",
}

/** The same colour as a dot in front of a calm text. */
export const TONE_DOT: Record<Tone, string> = {
  plain: "bg-foreground",
  ok: "bg-positive",
  changed: "bg-positive",
  update: "bg-warning",
  install: "bg-primary",
  fail: "bg-destructive",
  dim: "bg-muted-foreground/50",
  running: "bg-primary",
}
