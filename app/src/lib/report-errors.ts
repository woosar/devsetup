import { toast } from "sonner"

/** Shows why Rust refused something. */
export function reportErrors(request: Promise<unknown>): void {
  request.catch((reason: unknown) => reportRefusal(String(reason)))
}

export function reportRefusal(reason: string): void {
  toast.error(reason.charAt(0).toUpperCase() + reason.slice(1))
}
