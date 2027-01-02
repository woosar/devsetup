import { toast } from "sonner"

/** Shows why Rust refused something. */
export function reportErrors(request: Promise<unknown>): void {
  request.catch((reason: unknown) => {
    const text = String(reason)
    toast.error(text.charAt(0).toUpperCase() + text.slice(1))
  })
}
