import type { StepGroup } from "@/lib/protocol"

/** Short names for the list. The full label, which names versions and extras, is in the details. */
const STEP_NAMES: Record<string, string> = {
  system: "System upgrade",
  git: "Git",
  gh: "GitHub CLI",
  build: "C/C++ build tools",
  zsh: "Zsh",
  clipboard: "Clipboard",
  uv: "uv",
  rust: "Rust",
  dotnet: ".NET SDK",
  protobuf: "Protocol Buffers",
  node: "Node.js",
  tauri: "Tauri CLI",
  wsl: "WSL",
  podman: "Podman",
  "podman-desktop": "Podman Desktop",
  kube: "Kubernetes tools",
  prompt: "Prompt",
  theme: "Terminal theme",
  "shell-env": "Shell config",
}

export function stepName(id: string): string {
  return STEP_NAMES[id] ?? id
}

export const GROUPS: readonly { id: StepGroup; name: string }[] = [
  { id: "base", name: "Base" },
  { id: "shell", name: "Shell" },
  { id: "languages", name: "Languages" },
  { id: "containers", name: "Containers" },
]
