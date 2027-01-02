import * as React from "react"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { confirmPassword, refusePassword } from "@/lib/invocations"
import { reportErrors } from "@/lib/report-errors"

/** Asks for the password that sudo needs. It only passes through and is never kept in state. */
export function PasswordDialog({
  isOpen,
  onClose,
}: {
  isOpen: boolean
  onClose: () => void
}) {
  const cancel = () => {
    reportErrors(refusePassword())
    onClose()
  }
  return (
    <Dialog open={isOpen} onOpenChange={(open) => !open && cancel()}>
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        {/* Mounted with the dialog, so that nothing survives between two runs. */}
        <PasswordForm onDone={onClose} onCancel={cancel} />
      </DialogContent>
    </Dialog>
  )
}

function PasswordForm({
  onDone,
  onCancel,
}: {
  onDone: () => void
  onCancel: () => void
}) {
  const input = React.useRef<HTMLInputElement>(null)
  const [isAsking, setIsAsking] = React.useState(false)
  const [problem, setProblem] = React.useState<string | null>(null)

  const submit = (event: React.FormEvent) => {
    event.preventDefault()
    const field = input.current
    if (field === null || field.value === "" || isAsking) {
      return
    }
    const answer = confirmPassword(field.value)
    field.value = ""
    setIsAsking(true)
    setProblem(null)
    answer.then(onDone, (reason: unknown) => {
      setIsAsking(false)
      setProblem(String(reason))
      field.focus()
    })
  }

  return (
    <form onSubmit={submit} className="contents">
      <DialogHeader>
        <DialogTitle>Your password for sudo</DialogTitle>
        <DialogDescription>
          System packages need root. The password goes to sudo once for this run
          and is not stored.
        </DialogDescription>
      </DialogHeader>
      <div className="flex flex-col gap-1.5">
        <Input
          ref={input}
          type="password"
          aria-label="Password"
          aria-invalid={problem !== null}
          autoComplete="off"
          autoFocus
        />
        <p
          role="alert"
          className="min-h-5 text-[0.8rem] text-destructive empty:invisible"
        >
          {problem}
        </p>
      </div>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onCancel}>
          Cancel
        </Button>
        <Button type="submit" disabled={isAsking}>
          {isAsking ? "Asking sudo…" : "Continue"}
        </Button>
      </DialogFooter>
    </form>
  )
}
