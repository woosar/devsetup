/**
 * Sends texts one after the other, because Rust handles two requests at once in
 * any order. What comes in meanwhile goes out together.
 */
export function inOrder(
  send: (text: string) => Promise<void>
): (text: string) => void {
  let waiting = ""
  let isSending = false

  const sendNext = async () => {
    isSending = true
    while (waiting !== "") {
      const text = waiting
      waiting = ""
      // Whatever went wrong, the next keys still count.
      await send(text).catch(() => undefined)
    }
    isSending = false
  }

  return (text) => {
    waiting += text
    if (!isSending) {
      void sendNext()
    }
  }
}
