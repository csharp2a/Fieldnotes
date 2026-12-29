# Spike 001: Tauri desktop shell

**Question:** Can Tauri 2 scaffold and build a React/TypeScript desktop app on Craig’s Linux Mint host, using the installed system webview?

**Approach:** Scaffolded with `pnpm create tauri-app@latest` using the React/TypeScript template and Tauri 2. Host preflight found Rust/Cargo 1.99, Node 22, pnpm 12, and WebKitGTK 4.1.

## Verification

- `pnpm install` completed.
- `pnpm tauri build` was started and was still compiling during initial documentation; final result will be added when the tracked build exits.

## Verdict: PENDING

### What worked
- The official scaffold was created and dependencies installed.

### What didn't
- Build result is not yet recorded.

### Surprises
- The host has the required WebKitGTK development package; this reduces Linux setup risk on Craig’s Mint system.

### Recommendation for the real build
- Await the release build result. Separately verify tray/global-shortcut permissions and Windows packaging before calling the platform slice validated.
