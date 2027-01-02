import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"

interface EndTerminalDialogProps {
  isOpen: boolean
  onEnd: () => void
  onKeep: () => void
}

/** There is one terminal, so a new one ends what runs in the old one. */
export function EndTerminalDialog({
  isOpen,
  onEnd,
  onKeep,
}: EndTerminalDialogProps) {
  return (
    <AlertDialog open={isOpen} onOpenChange={(open) => !open && onKeep()}>
      <AlertDialogContent className="sm:max-w-lg!">
        <AlertDialogHeader>
          <AlertDialogTitle>The terminal is still in use</AlertDialogTitle>
          <AlertDialogDescription>
            This ends what runs in it. A run of devsetup can leave its current
            step half installed.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogAction variant="destructive" onClick={onEnd}>
            End it
          </AlertDialogAction>
          <AlertDialogCancel variant="default">Keep it</AlertDialogCancel>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
