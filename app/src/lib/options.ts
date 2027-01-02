import type { RunOption } from "@/lib/protocol"

interface OptionText {
  title: string
  hint: string
  placeholder?: string
}

/** What the window says about each option. Rust decides which ones there are and where they go. */
const OPTION_TEXTS: Record<string, OptionText> = {
  "--dry-run": {
    title: "Dry run",
    hint: "Report what a run would do and change nothing.",
  },
  "--skip-updates": {
    title: "Skip updates",
    hint: "Install what is missing and leave installed tools alone.",
  },
  "--force": {
    title: "Force reinstall",
    hint: "Download tools and write files again even when they are current.",
  },
  "--no-config": {
    title: "Tools only",
    hint: "Leave config files, shell startup files and the login shell alone.",
  },
  "--log-dir": {
    title: "Log folder",
    hint: "Every run writes its full transcript here.",
    placeholder: "~/dev_install_logs",
  },
  "--system-upgrade": {
    title: "Upgrade the whole system first",
    hint: "Runs apt upgrade or pacman -Syu before the other steps.",
  },
  "--no-aspire": {
    title: "Aspire",
    hint: "Also set up the Aspire CLI and its project templates.",
  },
  "--no-corepack": {
    title: "corepack and pnpm",
    hint: "Also set up corepack and pnpm for this Node.js.",
  },
  "--no-chsh": {
    title: "Login shell",
    hint: "Make zsh your login shell.",
  },
  "--no-kube-scaffold": {
    title: "Offline test contexts",
    hint: "Add two contexts to your kubeconfig that work without a cluster.",
  },
  "--node-version": {
    title: "Version",
    hint: "latest, lts, a line such as 22 or 22.14, or an exact version such as 22.14.0.",
  },
  "--dotnet-channel": {
    title: "Major version",
    hint: "latest or a major version such as 10.",
  },
  "--min-protoc": {
    title: "Oldest version",
    hint: "The step fails if protoc is older than this.",
  },
  "--theme": {
    title: "Colours",
    hint: "Applied to your terminals and the prompt.",
  },
}

export function optionText(option: RunOption): OptionText {
  return OPTION_TEXTS[option.id] ?? { title: option.label, hint: option.id }
}
