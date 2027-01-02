import { expect, test } from "vitest"

import { commandLine, formatElapsed, plural } from "@/lib/format"

test("the command quotes what a shell would split", () => {
  expect(commandLine([])).toBe("devsetup")
  expect(commandLine(["--log-dir", "C:\\my logs", "--only", "git,uv"])).toBe(
    'devsetup --log-dir "C:\\my logs" --only git,uv'
  )
})

test("times and counts read well", () => {
  expect(formatElapsed(67_900)).toBe("01:07")
  expect(plural(1, "step")).toBe("1 step")
  expect(plural(2, "step")).toBe("2 steps")
})
