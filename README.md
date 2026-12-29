# Local-first Markdown Notes

A local-first note-taking system built around portable Markdown files and attachments. The first production vertical slice now includes a Linux/Windows Tauri desktop shell, a Rust file/search core, a loopback HTTP API, GFM preview with Mermaid, and conflict-preserving note saves. OCR, clipping, the LAN/phone service, and MCP are not implemented yet.

## Project principles

- Markdown files and original attachments are the durable source of truth.
- The user chooses the library folder. The app must not require a proprietary cloud service or paid subscription.
- Linux and Windows desktop use must work offline. A responsive web interface serves phone access over LAN/VPN.
- Search indexes and other derived data must be rebuildable from the library.
- Provide a documented API and MCP integration; MCP should use the same supported API as other clients.
- Prefer a polished, configurable interface with a useful landing page over a plugin-assembly experience.

See [the product brief](docs/product-brief.md), [architecture baseline](docs/architecture.md), [local API](docs/api.md), and [spike results](spikes/README.md). Architecture choices remain subject to the recorded validation risks.

## Run the desktop app

Prerequisites are Rust, Node.js/pnpm, and the Tauri platform dependencies for your OS (WebKitGTK on Linux; WebView2 on Windows). From `apps/desktop`:

```sh
pnpm install
pnpm tauri dev
```

Open a folder containing Markdown files. Notes are edited in place; the SQLite search index is stored in the platform application-data directory, not in the library. Use `Ctrl+K` to focus search and `Ctrl+S` to save. GFM tables/task lists and Mermaid code fences render in the preview.

Build Linux packages with `pnpm tauri build` from `apps/desktop`. Build the Windows x64 MSI through the private repository’s **Build Windows MSI** GitHub Actions workflow; its installer artifact is retained for 14 days. The app is not yet a LAN server and still has no OCR or web clipper.
