import type {
  Line,
  Overview,
  Results,
  RunOption,
  RunStep,
  Step,
  StepGroup,
  Tone,
  Workspace,
} from "@/lib/protocol"

/** Made-up states of the app, for the screens that only a real installation reaches. */

function step(
  id: string,
  label: string,
  group: StepGroup,
  installed: string,
  latest: string,
  action: string,
  tone: Tone
): Step {
  return {
    id,
    label,
    group,
    choice: "selected",
    track: id === "dotnet" || id === "node" ? "stable" : null,
    installed,
    latest,
    action,
    tone,
    records: [{ tool: label, action, tone, installed, latest, note: "" }],
  }
}

export const STEPS: readonly Step[] = [
  step("git", "Git", "base", "2.51.0", "2.52.0", "update", "update"),
  step(
    "build",
    "Visual Studio Build Tools",
    "base",
    "17.14",
    "17.14",
    "up to date",
    "ok"
  ),
  step(
    "prompt",
    "PowerShell 7 + prompt",
    "shell",
    "7.5.4",
    "7.5.4",
    "up to date",
    "ok"
  ),
  step(
    "theme",
    "Terminal theme",
    "shell",
    "",
    "tokyo-night",
    "configure",
    "update"
  ),
  step("uv", "uv", "languages", "0.9.8", "0.9.8", "up to date", "ok"),
  step("rust", "Rust", "languages", "1.91.0", "1.92.0", "update", "update"),
  step(
    "dotnet",
    ".NET SDK + Aspire",
    "languages",
    "",
    "10.0.101",
    "install",
    "install"
  ),
  step("node", "Node.js", "languages", "26.0.0", "26.0.0", "up to date", "ok"),
  step(
    "protobuf",
    "protoc >= 33.0",
    "languages",
    "",
    "33.2",
    "install",
    "install"
  ),
  step("wsl", "WSL", "containers", "", "2.6.3", "install", "install"),
  step("podman", "Podman", "containers", "5.7.0", "5.7.0", "up to date", "ok"),
]

export const OPTIONS: readonly RunOption[] = [
  option("--dry-run", null, { kind: "flag", on: false }),
  option("--skip-updates", null, { kind: "flag", on: false }),
  option("--force", null, { kind: "flag", on: false }),
  option("--no-config", null, { kind: "flag", on: false }),
  option("--log-dir", null, { kind: "text", default: "", now: "" }),
  option("--node-version", "node", {
    kind: "text",
    default: "latest",
    now: "latest",
  }),
  option("--no-corepack", "node", { kind: "flag", on: true }),
  option("--theme", "theme", {
    kind: "choice",
    choices: ["tokyo-night"],
    now: "tokyo-night",
  }),
]

function option(
  id: string,
  owner: string | null,
  value: RunOption["value"]
): RunOption {
  return { id, label: id, step: owner, value }
}

export const PLAN: Workspace = {
  unsupported: null,
  resumed: false,
  platform: "Windows (x64)",
  check: { state: "done" },
  staleBecause: null,
  runsInTerminal: false,
  steps: [...STEPS],
  counts: { selected: 11, update: 3, install: 3, current: 5, failed: 0 },
  options: [...OPTIONS],
  dryRun: false,
  command: "devsetup",
  phase: { name: "planning" },
}

export function runStep(
  { id, installed, latest, label }: Step,
  state: RunStep["state"],
  failures: string[] = []
): RunStep {
  const outcomes: Record<RunStep["state"], [string, Tone]> = {
    queued: ["queued", "dim"],
    running: ["starting…", "running"],
    done:
      installed === latest ? ["up to date", "ok"] : ["installed", "changed"],
    failed: ["failed", "fail"],
    missed: ["not run", "dim"],
  }
  const [action, tone] = outcomes[state]
  const isReported = state === "done" || state === "failed"
  return {
    id,
    state,
    installed: isReported ? installed : "",
    latest: isReported ? latest : "",
    action,
    tone,
    records: isReported
      ? [
          {
            tool: label,
            action,
            tone,
            installed,
            latest,
            note:
              state === "failed"
                ? "exit code 1603. Close Visual Studio and run the step again."
                : "",
          },
        ]
      : [],
    failures,
  }
}

const LOG = "C:\\Users\\mia\\dev_install_logs\\devsetup-20260114-093012.log"

export function resultsOf(steps: RunStep[], cancelled = false): Results {
  const count = (tone: Tone) =>
    steps.flatMap((one) => one.records).filter((one) => one.tone === tone)
      .length
  const failed = count("fail")
  return {
    dryRun: false,
    steps,
    counts: {
      changed: count("changed"),
      failed,
      current: count("ok"),
      skipped: 0,
    },
    elapsedMs: 254_000,
    exitCode: failed > 0 ? 1 : 0,
    error: null,
    cancelled,
    canRetry: failed > 0,
    followUps: ["Open a new terminal, so that it finds the installed tools."],
    log: LOG,
    restart: "settled",
    restartDelaySeconds: "15",
  }
}

const FAILURES = [
  "winget exited with code 1603",
  "The installer could not replace C:\\Program Files\\dotnet\\dotnet.exe because another program uses it.",
]

const FAILED = STEPS.map((one) =>
  one.id === "dotnet" || one.id === "protobuf"
    ? runStep(one, "failed", FAILURES)
    : runStep(one, "done")
)

const STOPPED = STEPS.map((one, index) =>
  runStep(one, index < 4 ? "done" : "missed")
)

const DONE = STEPS.map((one) => runStep(one, "done"))

function finished(results: Results): Workspace {
  return { ...PLAN, phase: { name: "finished", results } }
}

/** What each scene starts with. */
export const SCENES: Record<string, Workspace> = {
  plan: PLAN,
  resumed: { ...PLAN, resumed: true },
  stale: { ...PLAN, staleBecause: "optionsChanged" },
  checkFailed: {
    ...PLAN,
    check: { state: "failed", error: "cannot reach github.com" },
  },
  failures: finished(resultsOf(FAILED)),
  cancelled: finished(resultsOf(STOPPED, true)),
  done: finished(resultsOf(DONE)),
  broken: finished({
    ...resultsOf([]),
    error: "do not run devsetup with sudo",
    exitCode: 1,
    followUps: [],
    log: null,
  }),
  restart: finished({ ...resultsOf(DONE), restart: "open" }),
  unsupported: {
    ...PLAN,
    unsupported: "unsupported operating system: macos",
    platform: null,
    steps: [],
  },
}

/** What a step prints, one line after the other. */
export function outputOf({ label, latest }: Step): Line[] {
  const plain = (text: string): Line => ({
    marker: "",
    markerTone: "plain",
    text,
    tone: "dim",
  })
  return [
    {
      marker: "[..]",
      markerTone: "running",
      text: `Installing ${label} ${latest}`,
      tone: "plain",
    },
    ...Array.from({ length: 30 }, (_, index) =>
      plain(`  downloading ${label} ${index + 1} of 30`)
    ),
    {
      marker: "[ok]",
      markerTone: "ok",
      text: `${label} ${latest} is installed`,
      tone: "plain",
    },
  ]
}

export const OVERVIEW: Overview = {
  checkedAt: 1_767_355_200,
  activity: "idle",
  updates: 1,
  tools: [
    {
      step: "git",
      tool: "Git",
      installed: "2.51.0",
      latest: "2.52.0",
      standing: "outdated",
    },
    {
      step: "node",
      tool: "Node.js",
      installed: "26.0.0",
      latest: "26.0.0",
      standing: "current",
    },
    {
      step: "podman",
      tool: "Podman",
      installed: "",
      latest: "5.7.0",
      standing: "missing",
    },
    {
      step: "uv",
      tool: "uv",
      installed: "0.9.8",
      latest: "",
      standing: "unclear",
    },
  ],
}
