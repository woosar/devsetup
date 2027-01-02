import { expect, test } from "vitest"

import { formatElapsed, plural } from "@/lib/format"

test("times and counts read well", () => {
  expect(formatElapsed(67_900)).toBe("01:07")
  expect(plural(1, "step")).toBe("1 step")
  expect(plural(2, "step")).toBe("2 steps")
})
