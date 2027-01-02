import type * as React from "react"

import { Collapsible, StepRow, rowElementId } from "@/components/step-row"
import type { Filter, Row } from "@/lib/rows"
import { GROUPS } from "@/lib/steps"

interface StepListProps {
  rows: readonly Row[]
  filter: Filter
  cursor: string | null
  open: string | null
  onToggle: ((id: string) => void) | null
  onOpen: (id: string) => void
  /** What stands above the rows. */
  toolbar: React.ReactNode
}

export function StepList({
  rows,
  filter,
  cursor,
  open,
  onToggle,
  onOpen,
  toolbar,
}: StepListProps) {
  return (
    <section className="@container flex min-w-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center border-b px-4">
        {toolbar}
      </div>
      <div className="min-h-0 flex-1 scroll-quiet overflow-y-auto py-2">
        <div
          role="listbox"
          aria-label="Steps"
          aria-multiselectable={onToggle !== null}
          aria-activedescendant={
            cursor === null ? undefined : rowElementId(cursor)
          }
          tabIndex={0}
          data-step-list
          className="outline-none"
        >
          {GROUPS.map((group) => {
            const members = rows.filter((row) => row.group === group.id)
            return (
              <div key={group.id} role="group" aria-label={group.name}>
                <Collapsible isHidden={members.every((row) => row.isHidden)}>
                  <h2 className="pt-3 pr-4 pb-1 pl-5.5 text-xs font-medium text-muted-foreground">
                    {group.name}
                  </h2>
                </Collapsible>
                {members.map((row) => (
                  <StepRow
                    key={row.id}
                    row={row}
                    filter={filter}
                    isCursor={cursor === row.id}
                    isOpen={open === row.id}
                    onToggle={onToggle}
                    onOpen={onOpen}
                  />
                ))}
              </div>
            )
          })}
        </div>
      </div>
    </section>
  )
}
