import { expect, test } from "vitest"

import { inOrder } from "@/lib/in-order"

test("what is typed meanwhile goes out together, in order", async () => {
  const sent: string[] = []
  const answers: (() => void)[] = []
  const type = inOrder((text) => {
    sent.push(text)
    return new Promise((resolve) => answers.push(resolve))
  })
  type("a")
  type("b")
  type("c")
  expect(sent).toEqual(["a"])
  answers[0]()
  await Promise.resolve()
  await Promise.resolve()
  await Promise.resolve()
  expect(sent).toEqual(["a", "bc"])
})

test("a failure doesn't stop what comes after it", async () => {
  const sent: string[] = []
  const type = inOrder((text) => {
    sent.push(text)
    return Promise.reject(new Error("gone"))
  })
  type("a")
  await new Promise((resolve) => setTimeout(resolve))
  type("b")
  expect(sent).toEqual(["a", "b"])
})
