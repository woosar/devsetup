import * as React from "react"
import { X } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

/** How much room the panel takes: details beside the list, or the log of a run. */
export type PanelSize = "details" | "log"

interface SidePanelProps {
  isOpen: boolean
  size: PanelSize
  label: string
  children: React.ReactNode
}

/** Slides in from the right. The list makes room, or is covered in a small window. */
export function SidePanel({ isOpen, size, label, children }: SidePanelProps) {
  // Keeps the last content while the panel slides out.
  const [shown, setShown] = React.useState({ children, size })
  if (isOpen && (shown.children !== children || shown.size !== size)) {
    setShown({ children, size })
  }
  return (
    <aside
      aria-label={label}
      inert={!isOpen}
      className={cn(
        "group/panel relative shrink-0 overflow-hidden border-l bg-sidebar transition-[width,border-color] duration-300 ease-out",
        "max-md:absolute max-md:inset-y-0 max-md:right-0 max-md:z-10",
        shown.size === "details"
          ? "[--panel:27rem]"
          : "[--panel:52vw] max-md:[--panel:62vw]",
        isOpen ? "w-(--panel)" : "w-0 border-transparent"
      )}
    >
      <div className="absolute inset-y-0 left-0 w-(--panel)">
        {shown.children}
      </div>
    </aside>
  )
}

/** The usual inside of a panel: a title that stays, and content that scrolls. */
export function PanelContent({
  title,
  subtitle,
  onClose,
  children,
}: {
  title: string
  /** Left out if it only repeats the title. */
  subtitle: string
  onClose: () => void
  children: React.ReactNode
}) {
  return (
    <div className="flex h-full flex-col">
      <div className="flex items-start gap-3 border-b px-5 py-3.5">
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-base font-semibold">{title}</h2>
          {subtitle !== title && (
            <p className="text-[0.8rem] text-muted-foreground">{subtitle}</p>
          )}
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Close"
          onClick={onClose}
        >
          <X />
        </Button>
      </div>
      <div className="min-h-0 flex-1 scroll-quiet divide-y overflow-y-auto">
        {children}
      </div>
    </div>
  )
}

export function PanelSection({
  title,
  children,
}: {
  title?: string
  children: React.ReactNode
}) {
  return (
    <section className="flex flex-col gap-4 px-5 py-4">
      {title !== undefined && (
        <h3 className="text-xs font-medium text-muted-foreground">{title}</h3>
      )}
      {children}
    </section>
  )
}
