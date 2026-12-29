import { Info, TriangleAlert } from "lucide-react"

/** What to do before the changes of a run work. */
export function FollowUps({ followUps }: { followUps: readonly string[] }) {
  return (
    <div className="flex shrink-0 animate-in gap-3 border-b bg-warning/10 px-6 py-3 text-[0.8rem] duration-300 fade-in-0">
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
      <div>
        <h2 className="font-medium">Before you go</h2>
        <ul className="mt-0.5 text-muted-foreground select-text">
          {followUps.map((followUp) => (
            <li key={followUp}>{followUp}</li>
          ))}
        </ul>
      </div>
    </div>
  )
}

/** The whole page on a system that devsetup has no steps for. */
export function Unsupported({ reason }: { reason: string }) {
  return (
    <main className="grid flex-1 place-items-center p-8">
      <div className="flex max-w-md flex-col items-center text-center">
        <Info className="size-8 text-muted-foreground" />
        <h1 className="mt-4 text-xl font-semibold tracking-tight">
          Not supported yet
        </h1>
        <p className="mt-2 text-sm text-muted-foreground">
          devsetup has no steps for this system. It works on Windows, Ubuntu,
          Debian and Arch, also inside WSL.
        </p>
        <p className="mt-4 font-mono text-xs text-muted-foreground select-text">
          {reason}
        </p>
      </div>
    </main>
  )
}
