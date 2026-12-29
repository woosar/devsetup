import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Kbd } from "@/components/ui/kbd"
import { SHORTCUTS } from "@/lib/shortcuts"

export function ShortcutSheet({
  isOpen,
  onOpenChange,
}: {
  isOpen: boolean
  onOpenChange: (open: boolean) => void
}) {
  return (
    <Dialog open={isOpen} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[calc(100vh-4rem)] scroll-quiet overflow-y-auto p-6 sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Keyboard shortcuts</DialogTitle>
          <DialogDescription>
            They work whenever you are not typing in a field.
          </DialogDescription>
        </DialogHeader>
        <div className="columns-2 gap-10">
          {SHORTCUTS.map((group) => (
            <section key={group.title} className="mb-5 break-inside-avoid">
              <h3 className="mb-2 text-xs font-medium text-muted-foreground">
                {group.title}
              </h3>
              <dl className="flex flex-col gap-1.5 text-[0.8rem]">
                {group.shortcuts.map(({ keys, label }) => (
                  <div
                    key={label}
                    className="flex items-center justify-between gap-4"
                  >
                    <dt>{label}</dt>
                    <dd className="flex gap-1">
                      {keys.map((key) => (
                        <Kbd key={key}>{key}</Kbd>
                      ))}
                    </dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  )
}
