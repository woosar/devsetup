/*
 * Builds the devsetup command and puts it where Tauri looks for the programs
 * it ships with the app, under the name Tauri expects: with the target triple.
 * Tauri runs this before it bundles, see src-tauri/tauri.bundle.conf.json.
 */
import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync } from "node:fs"
import path from "node:path"

const root = path.resolve(import.meta.dirname, "../..")
const ask = (program, ...args) =>
  execFileSync(program, args, { cwd: root, encoding: "utf8" }).trim()

const isDebug = process.env.TAURI_ENV_DEBUG === "true"
const host = ask("rustc", "--print", "host-tuple")
const target = process.env.TAURI_ENV_TARGET_TRIPLE ?? host
const isForHost = target === host

execFileSync(
  "cargo",
  [
    "build",
    "--package=devsetup",
    ...(isDebug ? [] : ["--release"]),
    ...(isForHost ? [] : [`--target=${target}`]),
  ],
  { cwd: root, stdio: "inherit" }
)

const { target_directory: targetDirectory } = JSON.parse(
  ask("cargo", "metadata", "--no-deps", "--format-version=1")
)
const extension = target.includes("windows") ? ".exe" : ""
const binaries = path.join(root, "app/src-tauri/binaries")
mkdirSync(binaries, { recursive: true })
copyFileSync(
  path.join(
    targetDirectory,
    isForHost ? "" : target,
    isDebug ? "debug" : "release",
    `devsetup${extension}`
  ),
  path.join(binaries, `devsetup-${target}${extension}`)
)
