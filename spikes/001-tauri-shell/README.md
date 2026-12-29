# Spike 001: Tauri desktop shell

**Question:** Can Tauri 2 scaffold and build a React/TypeScript desktop app on Craig’s Linux Mint host, using the installed system webview?

**Approach:** Scaffolded with `pnpm create tauri-app@latest` using the React/TypeScript template and Tauri 2. Host preflight found Rust/Cargo 1.99, Node 22, pnpm 12, and WebKitGTK 4.1.

## Verification

- `pnpm install` completed.
- `pnpm tauri build` completed successfully and produced `.deb` (2.53 MiB), `.rpm` (2.53 MiB), and AppImage (80.05 MiB) bundles on this host. It also emitted a Pacman tarball/PKGBUILD.
- The built Linux executable ran without output or immediate failure for 8 seconds; it was then stopped by the test timeout (exit 124, expected for a GUI app that remains open).

## Verdict: PARTIAL

### What worked
- The official scaffold was created and dependencies installed.
- Linux release build and package generation succeeded using the host’s WebKitGTK 4.1.
- The compiled app remained running for the 8-second launch check.

### What didn't
- Windows packaging and actual interaction testing were not performed.
- Tray and global-shortcut plugins were not integrated in this minimal scaffold.

### Surprises
- The host has the required WebKitGTK development package; this reduces Linux setup risk on Craig’s Mint system.

### Recommendation for the real build
- Keep Tauri 2 as the baseline. Add the tray/global-shortcut plugin in the real desktop shell and test the Windows installer on Windows/CI; do not infer cross-platform success from the Linux build.
