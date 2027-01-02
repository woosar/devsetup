import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import "./index.css"
import { App } from "@/App"
import { ThemeProvider } from "@/components/theme-provider"

/**
 * In development, `?mock=<scene>` plays a scene from src/dev/ instead of
 * asking Rust, for the screens that only a real installation reaches. A build
 * leaves this branch and the scenes out.
 */
async function playScene() {
  if (import.meta.env.DEV) {
    const scene = new URLSearchParams(location.search).get("mock")
    if (scene !== null) {
      const { play } = await import("@/dev/mock-backend")
      play(scene)
    }
  }
}

void playScene().then(() =>
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <ThemeProvider>
        <App />
      </ThemeProvider>
    </StrictMode>
  )
)
